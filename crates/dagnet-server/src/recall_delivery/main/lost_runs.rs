//! Runs that retention deletes before the target's Recall store holds them, so the host records each gap in the store once.

use std::collections::BTreeMap;

use chrono::TimeDelta;
use uuid::Uuid;

use crate::recall_delivery::_helpers::held::held;
use crate::recall_delivery::_helpers::lookups::{latest_report, shown_by_lookups};
use crate::recall_delivery::constants::{COUNTED, SUCCEEDED};
use crate::recall_delivery::models::{ExpiredRun, StoredRecallReport};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

/// The expired runs no delivery report shows as held: neither the target's latest successful report nor its latest counting report, made after the run ended, nor the counting reports made while it was recent, while it was near its prune date, `kept` after it ended, or by a listing that read it in the daily slice. A pass reads every recent run and every run near its prune date oldest first, and a store only gains rows, so a report holds every run it read that ended before its oldest missing one; the latest successful report keeps a store that broke since from losing runs it held, the others keep a location that went quiet, retention that ran late or was shortened, or a server that was down from losing runs it copied, and with no report the run is lost. `expired` holds only runs of targets that copy Recall to their own store.
pub async fn lost_runs(
    mut transaction: ControlTransaction,
    expired: &[ExpiredRun],
    kept: TimeDelta,
) -> Result<(ControlTransaction, Vec<ExpiredRun>), ControlError> {
    let mut reports: BTreeMap<(Uuid, String), Vec<StoredRecallReport>> = BTreeMap::new();
    let mut lost: Vec<ExpiredRun> = Vec::new();
    for run in expired {
        let key = (run.location_id, run.target.clone());
        if !reports.contains_key(&key) {
            let since = expired
                .iter()
                .filter(|other| other.location_id == run.location_id && other.target == run.target)
                .map(|other| other.ended_at)
                .min()
                .unwrap_or(run.ended_at);
            let mut latest: Vec<StoredRecallReport> = Vec::new();
            for counted in [SUCCEEDED, COUNTED] {
                let report;
                (transaction, report) = latest_report(transaction, (&key, counted), since).await?;
                latest.extend(report);
            }
            reports.insert(key.clone(), latest);
        }
        let latest: &[StoredRecallReport] = reports.get(&key).map_or(&[], Vec::as_slice);
        if latest.iter().any(|report| held(report, run.ended_at)) {
            continue;
        }
        let shown: bool;
        (transaction, shown) =
            shown_by_lookups(transaction, (&key, run.ended_at), (kept, latest)).await?;
        if !shown {
            lost.push(run.clone());
        }
    }
    Ok((transaction, lost))
}
