//! A sensor tick's outcome from what its function returned, queueing the runs it asked for through the host.

use std::collections::BTreeSet;

use crate::sensors::constants::{FUNCTION_FAILED, UNKNOWN_JOB};
use crate::sensors::models::{
    RequestedRun, SensorEvaluationOutcome, SensorFunctionOutcome, SensorRequests,
};
use crate::sensors::types::{Evaluation, SensorRuns};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// The tick's outcome from what the function returned; a request naming an unpublished job fails it, queueing nothing.
pub async fn apply_sensor_result<D: SensorRuns>(
    mut transaction: ControlTransaction,
    evaluation: &Evaluation<D>,
    outcome: SensorFunctionOutcome,
) -> Result<(ControlTransaction, Option<SensorEvaluationOutcome>), ControlError> {
    let (custom, runs, skip_reason) = match outcome {
        SensorFunctionOutcome::Handled { cursor } => (cursor, Vec::new(), None),
        SensorFunctionOutcome::Skipped { cursor, reason } => (cursor, Vec::new(), Some(reason)),
        SensorFunctionOutcome::Requested { cursor, runs } => (cursor, runs, None),
        SensorFunctionOutcome::Failed { error } => {
            return Ok((
                transaction,
                Some(SensorEvaluationOutcome::Failed {
                    code: FUNCTION_FAILED.into(),
                    error: Some(error),
                }),
            ));
        }
        SensorFunctionOutcome::TimedOut => {
            return Ok((transaction, Some(SensorEvaluationOutcome::TimedOut)));
        }
    };
    let runs: Vec<RequestedRun> = distinct(runs);
    let unknown;
    (transaction, unknown) = D::unknown_job(transaction, evaluation, &runs).await?;
    if let Some(job) = unknown {
        return Ok((
            transaction,
            Some(SensorEvaluationOutcome::Failed {
                code: UNKNOWN_JOB.into(),
                error: Some(format!(
                    "RunRequest names {job}, which target {} doesn't publish as a job or job group",
                    evaluation.target
                )),
            }),
        ));
    }
    let mut cursor = evaluation
        .cursor_after
        .clone()
        .unwrap_or_else(|| evaluation.cursor.clone());
    if evaluation.event.is_none() {
        cursor.custom = custom;
    }
    let mut requests = SensorRequests::default();
    for run in &runs {
        let reused;
        (transaction, reused) = requests
            .reuse_existing(transaction, evaluation.trigger_id, run)
            .await?;
        if !reused {
            (transaction, requests) = D::queue_run(transaction, evaluation, run, requests).await?;
        }
    }
    Ok((
        transaction,
        Some(SensorEvaluationOutcome::Completed {
            cursor,
            run_ids: requests.run_ids,
            skipped: requests.skipped,
            skip_reason,
            skipped_by: None,
        }),
    ))
}

/// `runs` without repeated `(job, run_key)` requests, in the order the function returned them.
fn distinct(runs: Vec<RequestedRun>) -> Vec<RequestedRun> {
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    runs.into_iter()
        .filter(|run| seen.insert((run.job.clone(), run.run_key.clone())))
        .collect()
}
