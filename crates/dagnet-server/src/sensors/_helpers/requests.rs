use crate::declarations::models::JobDefinition;
use crate::scheduler::models::AssetRun;
use crate::sensors::models::{RequestedRun, SensorRequests};
use crate::sensors::types::AssetEvaluation;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// The first requested job or group the evaluated snapshot doesn't publish, so the tick queues nothing.
pub(crate) async fn unknown_job(
    mut transaction: ControlTransaction,
    evaluation: &AssetEvaluation,
    runs: &[RequestedRun],
) -> Result<(ControlTransaction, Option<String>), ControlError> {
    for run in runs {
        let job;
        (transaction, job) = published_job(transaction, evaluation, &run.job).await?;
        if job.is_none() {
            return Ok((transaction, Some(run.job.clone())));
        }
    }
    Ok((transaction, None))
}

/// Queue the run for its key once, or record it skipped while a run of a `skip` job is active.
pub(crate) async fn queue_sensor_run(
    transaction: ControlTransaction,
    evaluation: &AssetEvaluation,
    run: &RequestedRun,
    requests: SensorRequests,
) -> Result<(ControlTransaction, SensorRequests), ControlError> {
    let job_key = run.job.as_str();
    let (transaction, job) = published_job(transaction, evaluation, job_key).await?;
    let job = job.ok_or(ControlError::Fenced(None))?;
    let overlap = job.overlap;
    requests
        .queue(
            transaction,
            (evaluation, run, overlap),
            |transaction, run_id| async move {
                let request = AssetRun {
                    run_id,
                    tick_id: None,
                    resource_overrides: Vec::new(),
                    no_job_settings: false,
                    reuse: false,
                    resolved_resources: Default::default(),
                    trigger_id: Some(evaluation.trigger_id),
                    requested_by: None,
                    priority: 0,
                    snapshot: None,
                    select: Vec::new(),
                    exclude: Vec::new(),
                    location_id: evaluation.location_id,
                    target: evaluation.target.clone(),
                    snapshot_id: evaluation.snapshot_id,
                    job_key: job_key.into(),
                    write_set: job
                        .selection
                        .iter()
                        .filter(|key| key.starts_with("asset:"))
                        .cloned()
                        .collect(),
                    selection: job.selection,
                    settings: job.settings,
                    job_concurrency_limits: job.job_concurrency_limits,
                    rerun_of_run_id: None,
                    chain_run_id: None,
                    kind: crate::runs::models::RunKind::Job,
                    parent_run_id: None,
                    member_attempt: None,
                    retry: None,
                };
                request.enqueue(transaction).await
            },
        )
        .await
}

async fn published_job(
    tx: ControlTransaction,
    evaluation: &AssetEvaluation,
    key: &str,
) -> Result<(ControlTransaction, Option<JobDefinition<serde_json::Value>>), ControlError> {
    let (tx,rows)=query(tx,"SELECT definition_json FROM {prefix}jobs WHERE location_id=$1 AND target=$2 AND snapshot_id=$3 AND job_key=$4 AND kind='job'",vec![Parameter::Id(evaluation.location_id),Parameter::Text(evaluation.target.clone()),Parameter::Id(evaluation.snapshot_id),Parameter::Text(key.into())]).await?;
    Ok((
        tx,
        rows.into_iter()
            .next()
            .map(|row| serde_json::from_value(row["definition_json"].clone()))
            .transpose()
            .map_err(|e| ControlError::Invalid(e.to_string()))?,
    ))
}

impl crate::sensors::types::SensorRuns for crate::sensors::models::AssetSensor {
    async fn unknown_job(
        transaction: ControlTransaction,
        evaluation: &AssetEvaluation,
        runs: &[RequestedRun],
    ) -> Result<(ControlTransaction, Option<String>), ControlError> {
        unknown_job(transaction, evaluation, runs).await
    }
    async fn queue_run(
        transaction: ControlTransaction,
        evaluation: &AssetEvaluation,
        run: &RequestedRun,
        requests: SensorRequests,
    ) -> Result<(ControlTransaction, SensorRequests), ControlError> {
        queue_sensor_run(transaction, evaluation, run, requests).await
    }
}
