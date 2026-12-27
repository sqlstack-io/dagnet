//! A person lists triggers only with view on every current node of the target; a sensor's source needs whatever more its host asks.

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::access::main::authorize_listed_nodes::authorize_listed_nodes;
use crate::api::models::DefaultRole;
use crate::declarations::_helpers::reads::{latest_ticks_in, upcoming_times};
use crate::declarations::main::triggers_in::triggers_in;
use crate::declarations::models::{PersonTriggerRecord, PublishedDeclarations, TriggerRecord};
use crate::declarations::types::PublishedReadHost;
use crate::sensors::main::newest_ticks_in::newest_ticks_in;
use crate::sensors::main::sensor_failing::sensor_failing;
use crate::sensors::models::SensorFailing;
use crate::snapshots::main::read_current_record::read_current_record;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::models::{ControlStore, TransactionMode};

pub async fn list_person_triggers<A, H: PublishedReadHost>(
    store: &ControlStore,
    (context, credentials): (&AuditContext, Uuid),
    (location_id, target): (Uuid, &str),
    default_role: DefaultRole,
) -> Result<Vec<PersonTriggerRecord<H::Trigger>>, ControlError>
where
    A: dagnet_auth::access::types::AccessAction + Send + Sync,
    DefaultRole: dagnet_auth::access::types::AmbientGrant<A>,
{
    let (transaction, _, current) = authorize_listed_nodes::<A>(
        begin(store, TransactionMode::Read).await?,
        (context, credentials),
        (location_id, target),
        default_role,
    )
    .await?;
    let (transaction, triggers) =
        triggers_in::<TriggerRecord<H::Trigger>>(transaction, (location_id, target)).await?;
    let (transaction, ticks) = latest_ticks_in(transaction, (location_id, target)).await?;
    let sensors = triggers.iter().any(|trigger| trigger.job_key.is_none());
    let (transaction, mut newest) = match sensors {
        true => newest_ticks_in::<H::Sensor>(transaction, (location_id, target)).await?,
        false => (transaction, BTreeMap::new()),
    };
    let (mut transaction, sources) = match sensors {
        true => {
            H::may_read_sources(transaction, credentials, (location_id, target, current)).await?
        }
        false => (transaction, false),
    };
    let mut failing: BTreeMap<Uuid, SensorFailing> = BTreeMap::new();
    for trigger in triggers.iter().filter(|trigger| trigger.job_key.is_none()) {
        let streak;
        (transaction, streak) =
            sensor_failing::<H::Sensor>(transaction, trigger.trigger_id).await?;
        failing.extend(streak.map(|streak| (trigger.trigger_id, streak)));
    }
    let (transaction, snapshot) = read_current_record(transaction, (location_id, target)).await?;
    let (transaction, declarations) = match snapshot {
        Some(snapshot) => H::declarations(transaction, snapshot.snapshot_id).await?,
        None => (transaction, PublishedDeclarations::default()),
    };
    commit(transaction).await?;
    let mut declared = declarations.triggers;
    let mut latest: BTreeMap<Uuid, _> = ticks
        .into_iter()
        .map(|tick| (tick.trigger_id, tick))
        .collect();
    triggers
        .into_iter()
        .map(|trigger| {
            Ok(PersonTriggerRecord {
                latest_tick: latest.remove(&trigger.trigger_id),
                latest_sensor_tick: newest.remove(&trigger.trigger_id),
                sensor_failing: failing.remove(&trigger.trigger_id),
                upcoming: upcoming_times(
                    H::schedule(&trigger.definition_json)?,
                    trigger.next_due_at,
                )?,
                declaration: match sources || trigger.job_key.is_some() {
                    true => declared.remove(&trigger.name),
                    false => None,
                },
                trigger,
            })
        })
        .collect()
}
