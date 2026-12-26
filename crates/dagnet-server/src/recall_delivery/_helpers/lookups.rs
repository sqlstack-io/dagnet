//! The stored delivery reports that may show a target's store held a run before retention deleted it.

use chrono::{DateTime, TimeDelta, Utc};
use uuid::Uuid;

use crate::location_health::constants::LOCATION_HEALTH_EVENT;
use crate::recall_delivery::_helpers::held::{had, held, read_in_slice};
use crate::recall_delivery::constants::{
    COUNTED, RECALL_DELIVERY_KIND, RECALL_DELIVERY_REPLY_SECONDS, SLICE_REPORT_SECONDS,
    SLICE_REPORTS,
};
use crate::recall_delivery::models::StoredRecallReport;
use crate::runs::constants::{
    RECALL_DELIVERY_PRUNE_EDGE_HOURS, RECALL_DELIVERY_PRUNE_LAG_HOURS, RECALL_DELIVERY_RECENT_HOURS,
};
use crate::runs::main::recall_delivery::slice_listed_from::slice_listed_from;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// Whether a report other than the latest ones shows the store had the run that ended at `ended_at`: the counting report made while it was recent, the one made near its prune date, `kept` after it ended, or one whose listing read it in the daily slice, found from the retention start the latest report names.
pub(crate) async fn shown_by_lookups(
    transaction: ControlTransaction,
    (key, ended_at): (&(Uuid, String), DateTime<Utc>),
    (kept, latest): (TimeDelta, &[StoredRecallReport]),
) -> Result<(ControlTransaction, bool), ControlError> {
    let reply = TimeDelta::seconds(i64::from(RECALL_DELIVERY_REPLY_SECONDS));
    let (transaction, recent) = reports_between(
        transaction,
        (key, ended_at + reply),
        (ended_at + TimeDelta::hours(RECALL_DELIVERY_RECENT_HOURS), 1),
    )
    .await?;
    if recent.iter().any(|report| had(report, ended_at)) {
        return Ok((transaction, true));
    }
    let (transaction, pruning) = reports_between(
        transaction,
        (
            key,
            ended_at + kept - TimeDelta::hours(RECALL_DELIVERY_PRUNE_EDGE_HOURS) + reply,
        ),
        (
            ended_at + kept + TimeDelta::hours(RECALL_DELIVERY_PRUNE_LAG_HOURS),
            1,
        ),
    )
    .await?;
    if pruning.iter().any(|report| held(report, ended_at)) {
        return Ok((transaction, true));
    }
    let (transaction, sliced) = slice_reports(transaction, (key, ended_at), latest).await?;
    let shown = sliced.iter().any(|report| read_in_slice(report, ended_at));
    Ok((transaction, shown))
}

/// The counting reports that arrived while the listings reading the run's slice as the one before their own ran, on the day of the latest report that names its retention start and the day before; none when no latest report names it.
async fn slice_reports(
    mut transaction: ControlTransaction,
    (key, ended_at): (&(Uuid, String), DateTime<Utc>),
    latest: &[StoredRecallReport],
) -> Result<(ControlTransaction, Vec<StoredRecallReport>), ControlError> {
    let Some((reported_at, since)) = latest
        .iter()
        .find_map(|report| Some((report.occurred_at, report.payload.report.health.since?)))
    else {
        return Ok((transaction, Vec::new()));
    };
    let today: DateTime<Utc> = reported_at
        .date_naive()
        .and_time(chrono::NaiveTime::MIN)
        .and_utc();
    let slice = TimeDelta::seconds(SLICE_REPORT_SECONDS);
    let mut found: Vec<StoredRecallReport> = Vec::new();
    for day in [today, today - TimeDelta::days(1)] {
        let Some(from) = slice_listed_from(ended_at, reported_at - since, day) else {
            continue;
        };
        let rows: Vec<StoredRecallReport>;
        (transaction, rows) = reports_between(
            transaction,
            (key, from - slice),
            (from + slice * 3, SLICE_REPORTS),
        )
        .await?;
        found.extend(rows);
    }
    Ok((transaction, found))
}

/// The target's newest counting reports, at most `limit`, that arrived after `after` and by `until`, read from the location's invocations of the days between, whose names sort by day.
async fn reports_between(
    transaction: ControlTransaction,
    ((location_id, target), after): (&(Uuid, String), DateTime<Utc>),
    (until, limit): (DateTime<Utc>, i64),
) -> Result<(ControlTransaction, Vec<StoredRecallReport>), ControlError> {
    let day =
        |at: DateTime<Utc>| Parameter::Text(format!("location/{location_id}/{}", at.date_naive()));
    query_records(
        transaction,
        &format!(
            "SELECT occurred_at, payload FROM {{events}} WHERE invocation_id>=$1 AND invocation_id<=$2 \
             AND event_type='{LOCATION_HEALTH_EVENT}' AND occurred_at>$3 AND occurred_at<=$4 \
             AND payload->>'location_id'=$5 AND payload->'report'->>'target'=$6 \
             AND payload->'report'->'health'->>'kind'=$7 AND {COUNTED} \
             ORDER BY occurred_at DESC LIMIT $8"
        ),
        vec![
            day(after),
            day(until),
            Parameter::Time(after),
            Parameter::Time(until),
            Parameter::Text(location_id.to_string()),
            Parameter::Text(target.clone()),
            Parameter::Text(RECALL_DELIVERY_KIND.to_owned()),
            Parameter::Integer(limit),
        ],
    )
    .await
}

/// The target's newest delivery report since `since` that matches `counted`.
pub(crate) async fn latest_report(
    transaction: ControlTransaction,
    ((location_id, target), counted): (&(Uuid, String), &str),
    since: DateTime<Utc>,
) -> Result<(ControlTransaction, Option<StoredRecallReport>), ControlError> {
    let (transaction, rows): (ControlTransaction, Vec<StoredRecallReport>) = query_records(
        transaction,
        &format!(
            "SELECT occurred_at, payload FROM {{events}} WHERE event_type='{LOCATION_HEALTH_EVENT}' \
             AND occurred_at>$1 AND payload->>'location_id'=$2 AND payload->'report'->>'target'=$3 \
             AND payload->'report'->'health'->>'kind'=$4 AND {counted} \
             ORDER BY storage_id DESC LIMIT 1"
        ),
        vec![
            Parameter::Time(since),
            Parameter::Text(location_id.to_string()),
            Parameter::Text(target.clone()),
            Parameter::Text(RECALL_DELIVERY_KIND.to_owned()),
        ],
    )
    .await?;
    Ok((transaction, rows.into_iter().next()))
}
