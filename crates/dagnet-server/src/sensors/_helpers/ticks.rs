//! Sensor ticks as a person reads them, projected from their recorded phases, for one sensor's history or each sensor's newest.

use std::collections::BTreeMap;

use dagnet_core::redaction::main::redact_text::redact_text;
use uuid::Uuid;

use crate::sensors::constants::{
    TICK_HANDLED, TICK_RUNNING, TICK_SKIPPED, TICK_STARTED, UNREADABLE_TICK,
};
use crate::sensors::models::{
    PersonSensorCursor, PersonSensorEvaluation, SensorCursor, SensorEvaluationFact,
    SensorEvaluationOutcome, StoredEvaluationEvent,
};
use crate::sensors::types::Sensor;

/// Ticks projected from their recorded phases, newest first; one that no longer decodes loses only its own details.
pub(crate) fn projected<S: Sensor>(
    events: Vec<StoredEvaluationEvent>,
    evidence: bool,
) -> Vec<PersonSensorEvaluation> {
    let mut checks: BTreeMap<Uuid, PersonSensorEvaluation> = BTreeMap::new();
    let mut unreadable: Vec<StoredEvaluationEvent> = Vec::new();
    for event in events {
        let Ok(fact) =
            serde_json::from_value::<SensorEvaluationFact<S, S::Event>>(event.fact_json.clone())
        else {
            unreadable.push(event);
            continue;
        };
        let request = &fact.request;
        let check = checks
            .entry(request.evaluation_id)
            .or_insert_with(|| PersonSensorEvaluation {
                evaluation_id: request.evaluation_id,
                phase: SensorEvaluationOutcome::Requested.phase().into(),
                outcome: TICK_RUNNING.into(),
                requested_at: request.requested_at,
                finished_at: None,
                cursor_before: shown_cursor(&request.cursor, evidence),
                cursor_after: None,
                event_id: request
                    .event
                    .as_ref()
                    .map(|event| S::subject(event).to_owned()),
                event_summary: request.event.as_ref().map(S::summary),
                run_ids: Vec::new(),
                skip_reason: None,
                failure_code: None,
                error: None,
                skipped_for: Vec::new(),
                abandoned_because: None,
                skipped_by: None,
                unreadable: None,
                definition_fingerprint: request.definition_fingerprint.clone(),
            });
        let outcome = fact.outcome;
        if outcome == SensorEvaluationOutcome::Requested {
            continue;
        }
        check.phase = outcome.phase().into();
        check.outcome = outcome.phase().into();
        check.finished_at = Some(event.occurred_at);
        match outcome {
            SensorEvaluationOutcome::Completed {
                cursor,
                run_ids,
                skipped,
                skip_reason,
                skipped_by,
            } => {
                check.skipped_by = skipped_by;
                check.cursor_after = Some(shown_cursor(&cursor, evidence));
                check.outcome = if !run_ids.is_empty() || !skipped.is_empty() {
                    TICK_STARTED
                } else if skip_reason.is_some() {
                    TICK_SKIPPED
                } else {
                    TICK_HANDLED
                }
                .into();
                check.run_ids = run_ids;
                check.skipped_for = skipped.iter().map(|skip| skip.active_run_id).collect();
                check.skip_reason = skip_reason
                    .filter(|_| evidence)
                    .map(|reason| redact_text(&reason));
            }
            SensorEvaluationOutcome::Failed { code, error } => {
                check.failure_code = Some(code);
                check.error = error.filter(|_| evidence).map(|error| redact_text(&error));
            }
            SensorEvaluationOutcome::Abandoned { reason } => {
                check.abandoned_because = Some(reason);
            }
            _ => {}
        }
    }
    with_unreadable(checks, unreadable)
}

/// A custom value is what the sensor computed from data it read, so it shows only with view.evidence.
pub(crate) fn shown_cursor(cursor: &SensorCursor, evidence: bool) -> PersonSensorCursor {
    PersonSensorCursor {
        event_storage_id: cursor.event_storage_id,
        custom: cursor
            .custom
            .as_deref()
            .filter(|_| evidence)
            .map(redact_text),
    }
}

/// The ticks newest first, with `events` put on them: an unreadable first phase matters only when no later one reads, a later one always.
fn with_unreadable(
    mut checks: BTreeMap<Uuid, PersonSensorEvaluation>,
    events: Vec<StoredEvaluationEvent>,
) -> Vec<PersonSensorEvaluation> {
    let requested: &str = SensorEvaluationOutcome::Requested.phase();
    let (first, later): (Vec<_>, Vec<_>) = events
        .into_iter()
        .partition(|event| event.phase == requested);
    for event in first {
        checks
            .entry(event.evaluation_id)
            .or_insert_with(|| unreadable_tick(&event));
    }
    for event in later {
        let check: &mut PersonSensorEvaluation = checks
            .entry(event.evaluation_id)
            .or_insert_with(|| unreadable_tick(&event));
        check.unreadable = Some(UNREADABLE_TICK.into());
        check.outcome = match event.phase.as_str() {
            "completed" => TICK_HANDLED.into(),
            phase => phase.into(),
        };
        check.phase = event.phase;
        check.finished_at = Some(event.occurred_at);
    }
    let mut ticks: Vec<PersonSensorEvaluation> = checks.into_values().collect();
    ticks.sort_by(|left, right| {
        (right.requested_at, right.evaluation_id).cmp(&(left.requested_at, left.evaluation_id))
    });
    ticks
}

/// What the columns say about a tick; its fingerprint is read on its own when the fact still has one.
fn unreadable_tick(event: &StoredEvaluationEvent) -> PersonSensorEvaluation {
    PersonSensorEvaluation {
        evaluation_id: event.evaluation_id,
        phase: SensorEvaluationOutcome::Requested.phase().into(),
        outcome: TICK_RUNNING.into(),
        requested_at: event.occurred_at,
        finished_at: None,
        cursor_before: PersonSensorCursor {
            event_storage_id: 0,
            custom: None,
        },
        cursor_after: None,
        event_id: event.subject_event_id.clone(),
        event_summary: None,
        run_ids: Vec::new(),
        skip_reason: None,
        failure_code: None,
        error: None,
        skipped_for: Vec::new(),
        abandoned_because: None,
        skipped_by: None,
        unreadable: Some(UNREADABLE_TICK.into()),
        definition_fingerprint: event.fact_json["request"]["definition_fingerprint"]
            .as_str()
            .unwrap_or_default()
            .into(),
    }
}

/// An unreadable completed tick started the runs that the recorded run requests name it for.
pub(crate) fn with_requested_runs(
    mut checks: Vec<PersonSensorEvaluation>,
    requests: &[(Uuid, Uuid)],
) -> Vec<PersonSensorEvaluation> {
    for check in checks.iter_mut().filter(|check| check.unreadable.is_some()) {
        check.run_ids = requests
            .iter()
            .filter(|(evaluation_id, _)| *evaluation_id == check.evaluation_id)
            .map(|(_, run_id)| *run_id)
            .collect();
        if check.outcome == TICK_HANDLED && !check.run_ids.is_empty() {
            check.outcome = TICK_STARTED.into();
        }
    }
    checks
}
