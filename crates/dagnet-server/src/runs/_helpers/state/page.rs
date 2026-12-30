//! Select the rows before loading host requests, events and waits. Counts ignore only the selected tab.

use crate::runs::models::{RunOrigin, RunPage, RunRowQuery, RunSummary, RunTabCounts};
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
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
        || !includes(&filter.kinds, &row.kind)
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

fn cursor(query: &RunRowQuery) -> Result<(u32, usize), ControlError> {
    let invalid = || ControlError::Invalid("Invalid run page cursor".into());
    let (window, offset) = query
        .cursor
        .as_deref()
        .unwrap_or("0:0")
        .split_once(':')
        .ok_or_else(invalid)?;
    let window = window.parse::<u32>().map_err(|_| invalid())?;
    let offset = offset.parse::<usize>().map_err(|_| invalid())?;
    if offset >= crate::runs::constants::RUN_WINDOW {
        return Err(invalid());
    }
    Ok((window, offset))
}

pub(crate) async fn select_page<H: RunHost>(
    transaction: ControlTransaction,
    scope: &[Parameter],
    query: &RunRowQuery,
) -> Result<(ControlTransaction, RunPage<Uuid>), ControlError> {
    let (window, offset) = cursor(query)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 1000) as usize;
    let mut parameters = scope.to_vec();
    parameters.push(Parameter::Integer(i64::from(window) * 1000));
    let node = if let Some(key) = query.filter.node_keys.first() {
        parameters.push(Parameter::Text(key.clone()));
        format!(
            "AND EXISTS (SELECT 1 FROM {{prefix}}run_nodes n WHERE n.run_id=r.run_id AND n.node_key=$4 AND n.kind IN ({}))",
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
    let sql = format!(
        "SELECT r.run_id, r.parent_run_id, r.queued_at, r.kind, r.origin, r.status, r.job_key, \
        {name} AS snapshot_name, t.name AS trigger_name, r.requested_by, u.name AS requester_name \
        FROM {{prefix}}runs r LEFT JOIN {{prefix}}triggers t ON t.trigger_id=r.trigger_id \
        LEFT JOIN {{prefix}}principals u ON 'principal:' || CAST(u.principal_id AS TEXT)=r.requested_by {join} \
        WHERE r.location_id=$1 AND r.target=$2 {node} ORDER BY r.queued_at DESC, r.run_id DESC LIMIT 1000 OFFSET $3"
    );
    let (mut transaction, rows) =
        query_records::<RunSummary>(transaction, &sql, parameters.clone()).await?;
    let mut counts = RunTabCounts::default();
    if window != 0 {
        parameters[2] = Parameter::Integer(0);
        let newest;
        (transaction, newest) = query_records::<RunSummary>(transaction, &sql, parameters).await?;
        for row in &newest {
            selected(row, query, Some(&mut counts));
        }
    }
    let mut children: BTreeMap<Uuid, usize> = BTreeMap::new();
    let mut ids: Vec<Uuid> = Vec::new();
    for row in &rows {
        if let Some(parent) = row.parent_run_id {
            *children.entry(parent).or_default() += 1;
        }
        if selected(row, query, (window == 0).then_some(&mut counts)) {
            ids.push(row.run_id);
        }
    }
    let next_cursor = if offset + limit < ids.len() {
        Some(format!("{window}:{}", offset + limit))
    } else if rows.len() == crate::runs::constants::RUN_WINDOW {
        Some(format!("{}:0", u64::from(window) + 1))
    } else {
        None
    };
    let ids = ids.into_iter().skip(offset).take(limit).collect::<Vec<_>>();
    children.retain(|id, _| ids.contains(id));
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
