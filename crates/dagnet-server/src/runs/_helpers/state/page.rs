//! Select the rows before loading host requests, events and waits. Counts ignore only the selected tab.

use crate::runs::models::{RunKind, RunOrigin, RunPage, RunRowQuery, RunSummary, RunTabCounts};
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query as read;
use dagnet_store::store::main::query_records::query_records;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use std::collections::BTreeMap;
use uuid::Uuid;

fn includes(values: &[String], value: &str) -> bool {
    values.is_empty() || values.iter().any(|item| item == value)
}

fn matches(row: &RunSummary, query: &RunRowQuery) -> bool {
    let filter = &query.filter;
    if (query.parent_run_id.is_some() || !query.include_children)
        && query.parent_run_id != row.parent_run_id
        || query.since.is_some_and(|since| row.queued_at < since)
        || query.until.is_some_and(|until| row.queued_at >= until)
        || !filter.kinds.is_empty() && !filter.kinds.iter().any(|kind| kind.as_str() == row.kind)
        || !includes(&filter.origins, &row.origin)
        || !includes(&filter.statuses, &row.status)
        || !includes(
            &filter.snapshot_names,
            row.snapshot_name.as_deref().unwrap_or("default"),
        )
    {
        return false;
    }
    let job = row.job_key.as_deref().unwrap_or_default();
    let trigger = row.trigger_name.as_deref().unwrap_or_default();
    let named = |values: &[String], value: &str| {
        values.is_empty() || includes(values, &value.to_lowercase())
    };
    if !named(&filter.job_keys, job)
        || !filter.schedules.is_empty()
            && (row.origin != RunOrigin::Schedule.as_str() || !named(&filter.schedules, trigger))
        || !filter.sensors.is_empty()
            && (row.origin != RunOrigin::Sensor.as_str() || !named(&filter.sensors, trigger))
        || !filter.ids.is_empty()
            && !filter
                .ids
                .iter()
                .any(|prefix| row.run_id.to_string().starts_with(prefix))
    {
        return false;
    }
    let (name, display) = match row.requested_by.strip_prefix("principal:") {
        Some(id) => (id, row.requester_name.as_deref().unwrap_or(id)),
        None => {
            let actor = row.trigger_name.as_deref().unwrap_or(&row.requested_by);
            (actor, actor)
        }
    };
    (named(&filter.requested_by, name) || named(&filter.requested_by, display))
        && (filter.text.is_empty()
            || format!("{} {job} {trigger} {name} {display}", row.run_id)
                .to_lowercase()
                .contains(&filter.text))
}

/// Count the newest window even when the page asks for older runs.
fn selected(row: &RunSummary, query: &RunRowQuery, counts: Option<&mut RunTabCounts>) -> bool {
    if !matches(row, query) {
        return false;
    }
    let active = matches!(
        row.status.as_str(),
        "queued" | "launched" | "running" | "unresponsive"
    );
    if let Some(counts) = counts {
        counts.active += usize::from(active);
        counts.queued += usize::from(matches!(row.status.as_str(), "queued"));
    }
    match query.tab.as_deref() {
        Some("active") => active,
        Some(status @ ("queued" | "failed" | "cancelled")) => row.status == status,
        _ => true,
    }
}

/// Normalize once, rather than once per candidate row. Snapshot names stay case sensitive.
pub(crate) fn normalize(query: &mut RunRowQuery) {
    let filter = &mut query.filter;
    for values in [
        &mut filter.job_keys,
        &mut filter.schedules,
        &mut filter.sensors,
        &mut filter.requested_by,
    ] {
        for value in values {
            *value = value.to_lowercase();
        }
    }
    for id in &mut filter.ids {
        *id = id.to_lowercase().trim_start_matches("run-").to_owned();
    }
    filter.text = filter.text.trim().to_lowercase();
}

pub(crate) async fn select_page<H: RunHost>(
    transaction: ControlTransaction,
    scope: &[Parameter],
    query: &RunRowQuery,
) -> Result<(ControlTransaction, RunPage<Uuid>), ControlError> {
    let limit = query.limit.unwrap_or(50).clamp(1, 1000) as usize;
    let mut parameters = scope.to_vec();
    let node = if let Some(key) = query.filter.node_keys.first() {
        parameters.push(Parameter::Text(key.clone()));
        format!(
            "AND EXISTS (SELECT 1 FROM {{prefix}}run_nodes n WHERE n.run_id=r.run_id AND n.node_key=$3 AND n.kind IN ({}))",
            H::LISTED_NODE_KINDS
        )
    } else {
        String::new()
    };
    let (name, join) = if H::DEFAULT_SNAPSHOT_NAME.is_some()
        && !query.filter.snapshot_names.is_empty()
    {
        (
            "p.name",
            "LEFT JOIN {prefix}publications p ON p.snapshot_id=r.snapshot_id AND p.generation IS NOT NULL",
        )
    } else {
        ("NULL", "")
    };
    let parent = if let Some(id) = query.parent_run_id {
        parameters.push(Parameter::Id(id));
        format!("AND r.parent_run_id=${}", parameters.len())
    } else {
        String::new()
    };
    let sql = |after: &str| {
        format!(
            "SELECT r.run_id, r.parent_run_id, r.queued_at, r.kind, r.origin, r.status, r.job_key, \
        {name} AS snapshot_name, t.name AS trigger_name, r.requested_by, u.name AS requester_name \
        FROM {{prefix}}runs r LEFT JOIN {{prefix}}triggers t ON t.trigger_id=r.trigger_id \
        LEFT JOIN {{prefix}}principals u ON 'principal:' || CAST(u.principal_id AS TEXT)=r.requested_by {join} \
        WHERE r.location_id=$1 AND r.target=$2 {node} {parent} {after} ORDER BY r.queued_at DESC, r.run_id DESC LIMIT 1000"
        )
    };
    let (transaction, queue) = read(transaction, "SELECT COUNT(*) AS total FROM (SELECT 1 FROM {prefix}runs WHERE location_id=$1 AND target=$2 AND status='queued' AND worker_instance IS NULL LIMIT 1000) q", scope.to_vec()).await?;
    let mut counts = RunTabCounts {
        queue: queue[0]["total"].as_u64().unwrap_or_default(),
        ..Default::default()
    };
    let (mut transaction, mut rows) =
        query_records::<RunSummary>(transaction, &sql(""), parameters.clone()).await?;
    if let Some(cursor) = &query.cursor {
        let (time, id): (chrono::DateTime<chrono::Utc>, Uuid) = serde_json::from_str(cursor)
            .map_err(|_| ControlError::Invalid("Invalid run page cursor".into()))?;
        for row in &rows {
            selected(row, query, Some(&mut counts));
        }
        parameters.extend([Parameter::Time(time), Parameter::Id(id)]);
        let after = format!(
            "AND (r.queued_at, r.run_id) < (${}, ${})",
            parameters.len() - 1,
            parameters.len()
        );
        (transaction, rows) =
            query_records::<RunSummary>(transaction, &sql(&after), parameters).await?;
    }
    let mut ids: Vec<Uuid> = Vec::new();
    let mut groups: Vec<Parameter> = Vec::new();
    let mut end = None;
    let mut more = rows.len() == crate::runs::constants::RUN_WINDOW;
    for row in &rows {
        if selected(row, query, query.cursor.is_none().then_some(&mut counts)) {
            if ids.len() == limit {
                more = true;
                continue;
            }
            if row.kind == RunKind::JobGroup.as_str() {
                groups.push(Parameter::Id(row.run_id));
            }
            ids.push(row.run_id);
        }
        if ids.len() < limit || ids.last() == Some(&row.run_id) {
            end = Some((row.queued_at, row.run_id));
        }
    }
    let next_cursor = more.then(|| serde_json::json!(end).to_string());
    let mut children: BTreeMap<Uuid, usize> = BTreeMap::new();
    if !groups.is_empty() {
        let mut args = scope.to_vec();
        if let Some(key) = query.filter.node_keys.first() {
            args.push(Parameter::Text(key.clone()));
        }
        let first = args.len() + 1;
        args.extend(groups);
        let sql = format!(
            "SELECT r.parent_run_id, COUNT(*) AS total FROM {{prefix}}runs r WHERE r.location_id=$1 AND r.target=$2 {node} AND r.parent_run_id IN ({}) GROUP BY r.parent_run_id",
            Parameter::placeholders(first..=args.len())
        );
        let totals;
        (transaction, totals) = read(transaction, &sql, args).await?;
        for row in totals {
            let id = serde_json::from_value(row["parent_run_id"].clone())
                .map_err(|e| ControlError::Invalid(e.to_string()))?;
            children.insert(id, row["total"].as_u64().unwrap_or_default() as usize);
        }
    }
    Ok((
        transaction,
        RunPage {
            runs: ids,
            unreadable: Vec::new(),
            children,
            counts,
            next_cursor,
        },
    ))
}
