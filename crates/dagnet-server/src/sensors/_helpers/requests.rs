use crate::declarations::models::JobDefinition;
use crate::scheduler::main::active_job_run::active_job_run;
use crate::scheduler::models::AssetRun;
use crate::sensors::models::{RequestedRun, SensorRequests, SkippedRequest};
use crate::sensors::types::AssetEvaluation;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use uuid::Uuid;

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
    mut requests: SensorRequests,
) -> Result<(ControlTransaction, SensorRequests), ControlError> {
    let (run_key, job_key) = (run.run_key.as_str(), run.job.as_str());
    let (transaction, rows) = query(
        transaction,
        "SELECT run_id FROM {prefix}run_requests WHERE trigger_id=$1 AND job_key=$2 AND run_key=$3",
        vec![
            Parameter::Id(evaluation.trigger_id),
            Parameter::Text(job_key.into()),
            Parameter::Text(run_key.into()),
        ],
    )
    .await?;
    if let Some(row) = rows.into_iter().next() {
        requests.run_ids.push(
            serde_json::from_value(row["run_id"].clone())
                .map_err(|error| ControlError::Invalid(error.to_string()))?,
        );
        return Ok((transaction, requests));
    }
    let (transaction, job) = published_job(transaction, evaluation, job_key).await?;
    let job = job.ok_or(ControlError::Fenced(None))?;
    let overlap = job.overlap;
    let (transaction, active) = if overlap.is_queue() {
        (transaction, None)
    } else {
        active_job_run(
            transaction,
            (evaluation.location_id, &evaluation.target, job_key),
        )
        .await?
    };
    if let Some(active_run_id) = active {
        requests.skipped.push(SkippedRequest {
            run_key: run_key.into(),
            active_run_id,
        });
        return Ok((transaction, requests));
    }
    let run_id = Uuid::new_v5(
        &evaluation.trigger_id,
        format!("{job_key}\u{0}{run_key}").as_bytes(),
    );
    let request = AssetRun {
        run_id,
        tick_id: None,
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
        pools: job.pools,
        rerun_of_run_id: None,
        chain_run_id: None,
        kind: crate::runs::models::RunKind::Job,
        parent_run_id: None,
        member_attempt: None,
    };
    let transaction = request.enqueue(transaction).await?;
    let (transaction, _) = query(transaction,
        "INSERT INTO {prefix}run_requests (trigger_id,job_key,run_key,evaluation_id,run_id) VALUES ($1,$2,$3,$4,$5)",
        vec![Parameter::Id(evaluation.trigger_id), Parameter::Text(job_key.into()), Parameter::Text(run_key.into()), Parameter::Id(evaluation.evaluation_id), Parameter::Id(run_id)]).await?;
    requests.run_ids.push(run_id);
    Ok((transaction, requests))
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
