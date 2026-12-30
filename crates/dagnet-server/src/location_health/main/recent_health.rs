//! The newest health observations of a location: reported events and instance liveness rows.

use uuid::Uuid;

use crate::location_health::constants::{LOCATION_HEALTH_EVENT, RECENT_HEALTH_LIMIT};
use crate::location_health::models::Observation;
use crate::location_health::types::LocationReport;
use crate::platform::constants::LOCATION_RETENTION_DAYS;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// At most 100, newest first, from the health retention window plus instance check-ins, of every target or only `target`.
pub async fn recent_health<R: LocationReport>(
    transaction: ControlTransaction,
    location_id: Uuid,
    target: Option<&str>,
) -> Result<(ControlTransaction, Vec<Observation<R>>), ControlError> {
    let today = transaction.now.date_naive();
    let days = 0..=LOCATION_RETENTION_DAYS;
    let target_placeholder = days.clone().count() + 1;
    let (event_target, instance_target) = match target {
        Some(_) => (
            format!(" AND payload->'report'->>'target'=${target_placeholder}"),
            " AND target=$2",
        ),
        None => (String::new(), ""),
    };
    let unstated = unstated_clause(R::UNSTATED_KINDS);
    let target_parameter: Vec<Parameter> = target
        .map(|target| Parameter::Text(target.to_owned()))
        .into_iter()
        .collect();
    let daily = days
        .clone()
        .map(|day| {
            format!("SELECT * FROM (SELECT occurred_at AS received_at, invocation_sequence, payload FROM {{events}} \
                WHERE invocation_id=${} AND event_type='{LOCATION_HEALTH_EVENT}'{event_target}{unstated} ORDER BY invocation_sequence DESC LIMIT 100) day_{day}", day + 1)
        })
        .collect::<Vec<_>>()
        .join(" UNION ALL ");
    let (transaction, rows) = query(
        transaction,
        &format!(
            "SELECT received_at, payload FROM ({daily}) observations \
            ORDER BY received_at DESC, invocation_sequence DESC LIMIT 100"
        ),
        days.map(|day| {
            Parameter::Text(format!(
                "location/{location_id}/{}",
                today - chrono::TimeDelta::days(day)
            ))
        })
        .chain(target_parameter.clone())
        .collect(),
    )
    .await?;
    let mut observations: Vec<Observation<R>> = rows
        .into_iter()
        .map(|mut row| {
            let report = row
                .remove("payload")
                .and_then(|mut payload| payload.get_mut("report").map(serde_json::Value::take))
                .ok_or_else(|| ControlError::Invalid("location health report is missing".into()))?;
            row.insert("report".into(), report);
            decode_row(row)
        })
        .collect::<Result<_, _>>()?;
    let check_ins = if R::ACCEPTS_CALENDAR_CHECK_INS {
        ""
    } else {
        " AND COALESCE(CAST(health_json->>'calendar_renewal' AS TEXT),'') NOT IN ('1','true')"
    };
    let (transaction, instances) = query(
        transaction,
        &format!(
            "SELECT last_seen_at AS received_at, health_json AS report FROM {{prefix}}location_instances \
         WHERE location_id=$1{instance_target}{check_ins} ORDER BY last_seen_at DESC LIMIT 100"
        ),
        std::iter::once(Parameter::Id(location_id))
            .chain(target_parameter)
            .collect(),
    )
    .await?;
    observations.extend(
        instances
            .into_iter()
            .map(decode_row)
            .collect::<Result<Vec<Observation<R>>, _>>()?,
    );
    observations.sort_by_key(|observation| std::cmp::Reverse(observation.received_at));
    observations.truncate(RECENT_HEALTH_LIMIT);
    Ok((transaction, observations))
}

/// The filter leaving out `kinds`; empty when there are none.
fn unstated_clause(kinds: &[&str]) -> String {
    if kinds.is_empty() {
        return String::new();
    }
    let quoted: Vec<String> = kinds.iter().map(|kind| format!("'{kind}'")).collect();
    format!(
        " AND payload->'report'->'health'->>'kind' NOT IN ({})",
        quoted.join(",")
    )
}
