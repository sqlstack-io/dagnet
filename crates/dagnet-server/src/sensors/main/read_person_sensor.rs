//! A person sees a sensor's cursor, recent ticks and run requests only with view on every current node; what the function wrote also needs view.evidence.

use dagnet_core::redaction::main::redact_text::redact_text;
use uuid::Uuid;

use crate::access::main::authorize_listing::authorize_listing;
use crate::access::main::holds_target_in::holds_target_in;
use crate::api::models::DefaultRole;
use crate::scheduler::models::TriggerStatus;
use crate::sensors::_helpers::ticks::{projected, shown_cursor, with_requested_runs};
use crate::sensors::main::paused_at::paused_at;
use crate::sensors::main::sensor_failing::sensor_failing;
use crate::sensors::models::{
    EventScope, PausedSensor, PersonSensorEvaluation, PersonSensorRunRequest, PersonSensorState,
    StoredEvaluationEvent, StoredRunRequest, StoredSensor,
};
use crate::sensors::types::{Sensor, SensorReadAccess};
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlStore, ControlTransaction, Parameter, TransactionMode};

/// `None` when no sensor by that ID is in this location and target; authorization runs first either way.
pub async fn read_person_sensor<A, S>(
    store: &ControlStore,
    (context, credentials): (&AuditContext, Uuid),
    ((location_id, target), (trigger_id, limit)): ((Uuid, &str), (Uuid, u32)),
    default_role: DefaultRole,
) -> Result<Option<PersonSensorState>, ControlError>
where
    A: SensorReadAccess + Send + Sync,
    S: Sensor,
    DefaultRole: dagnet_auth::access::types::AmbientGrant<A>,
{
    let (transaction, _) = authorize_listing::<A>(
        begin(store, TransactionMode::Read).await?,
        (context, credentials),
        (location_id, target),
        default_role,
    )
    .await?;
    let (transaction, evidence) = holds_target_in(
        transaction,
        credentials,
        (A::VIEW_EVIDENCE, location_id, target),
        default_role,
    )
    .await?;
    let (transaction, sensors): (_, Vec<StoredSensor<S>>) = query_records(
        transaction,
        "SELECT t.definition_json, t.snapshot_id, s.cursor_json, s.status FROM {prefix}triggers t \
         LEFT JOIN {prefix}trigger_state s ON s.trigger_id=t.trigger_id \
         WHERE t.trigger_id=$1 AND t.location_id=$2 AND t.target=$3 AND t.kind='sensor'",
        vec![
            Parameter::Id(trigger_id),
            Parameter::Id(location_id),
            Parameter::Text(target.into()),
        ],
    )
    .await?;
    let Some(sensor) = sensors.into_iter().next() else {
        commit(transaction).await?;
        return Ok(None);
    };
    let limit = Parameter::Integer(i64::from(limit.min(1000)));
    let (transaction, requests): (_, Vec<StoredRunRequest>) = query_records(
        transaction,
        "SELECT q.run_key, q.run_id, q.evaluation_id, r.queued_at, r.status FROM {prefix}run_requests q \
         JOIN {prefix}runs r ON r.run_id=q.run_id WHERE q.trigger_id=$1 \
         ORDER BY r.queued_at DESC, q.run_key LIMIT $2",
        vec![Parameter::Id(trigger_id), limit.clone()],
    )
    .await?;
    let (transaction, evaluations) =
        evaluations::<S>(transaction, (trigger_id, limit), (evidence, &requests)).await?;
    let (transaction, failing) = sensor_failing::<S>(transaction, trigger_id).await?;
    let scope = EventScope {
        trigger_id,
        location_id,
        target,
        snapshot_id: sensor.snapshot_id,
        origin: None,
    };
    let (transaction, paused) =
        paused_sensor::<A, S>(transaction, (scope, (credentials, default_role)), &sensor).await?;
    commit(transaction).await?;
    let run_requests: Vec<PersonSensorRunRequest> = requests
        .into_iter()
        .map(|request| PersonSensorRunRequest {
            run_key: if evidence {
                redact_text(&request.run_key)
            } else {
                String::new()
            },
            run_id: request.run_id,
            evaluation_id: request.evaluation_id,
            queued_at: request.queued_at,
            status: request.status,
        })
        .collect();
    Ok(Some(PersonSensorState {
        failing,
        cursor: sensor
            .cursor_json
            .as_ref()
            .map(|cursor| shown_cursor(cursor, evidence)),
        definition_fingerprint: sensor.definition_json.fingerprint()?,
        evaluations,
        run_requests,
        paused,
    }))
}

/// The newest `limit` ticks, each projected from its recorded phases, with the runs `requests` started for it.
async fn evaluations<S: Sensor>(
    transaction: ControlTransaction,
    (trigger_id, limit): (Uuid, Parameter),
    (evidence, requests): (bool, &[StoredRunRequest]),
) -> Result<(ControlTransaction, Vec<PersonSensorEvaluation>), ControlError> {
    let (transaction, events): (_, Vec<StoredEvaluationEvent>) = query_records(
        transaction,
        "SELECT evaluation_id, phase, occurred_at, subject_event_id, fact_json FROM {prefix}sensor_evaluation_events WHERE trigger_id=$1 \
         AND evaluation_id IN (SELECT evaluation_id FROM {prefix}sensor_evaluation_events \
         WHERE trigger_id=$1 AND phase='requested' ORDER BY occurred_at DESC LIMIT $2)",
        vec![Parameter::Id(trigger_id), limit],
    )
    .await?;
    let started: Vec<(Uuid, Uuid)> = requests
        .iter()
        .map(|request| (request.evaluation_id, request.run_id))
        .collect();
    Ok((
        transaction,
        with_requested_runs(projected::<S>(events, evidence), &started),
    ))
}

/// What a person sees of a paused sensor: its backlog, when an operator paused it, and its `on_resume`; `None` while it runs.
async fn paused_sensor<A, S>(
    transaction: ControlTransaction,
    (scope, (principal_id, default_role)): (EventScope<'_>, (Uuid, DefaultRole)),
    sensor: &StoredSensor<S>,
) -> Result<(ControlTransaction, Option<PausedSensor>), ControlError>
where
    A: SensorReadAccess,
    S: Sensor,
    DefaultRole: dagnet_auth::access::types::AmbientGrant<A>,
{
    if sensor.status != Some(TriggerStatus::Paused) {
        return Ok((transaction, None));
    }
    let cursor = sensor.cursor_json.clone().unwrap_or_default();
    let (transaction, backlog) = sensor
        .definition_json
        .backlog(transaction, scope, &cursor)
        .await?;
    let (mut transaction, paused_at) = paused_at(transaction, scope.trigger_id).await?;
    let mut can_skip = true;
    for action in [A::TRIGGER_TOGGLE, A::SENSOR_RESET_CURSOR] {
        let held;
        (transaction, held) = holds_target_in(
            transaction,
            principal_id,
            (action, scope.location_id, scope.target),
            default_role,
        )
        .await?;
        can_skip &= held;
    }
    let paused = PausedSensor {
        backlog,
        paused_at,
        on_resume: sensor.definition_json.on_resume(),
        can_skip,
    };
    Ok((transaction, Some(paused)))
}
