//! Views are replaced, never edited: a refresh diffs the store's states against the held view and pushes the difference.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};

use crate::api::models::{ChangeNotice, NodeStatusUpdate};
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use uuid::Uuid;

use crate::node_states::constants::MAX_PUSHED_NODE_STATES;
use crate::node_states::models::{NodeStateCache, NodeStatesWatch, TargetCache, TargetView};
use crate::node_states::types::{HeldTarget, NodeStateHost};
use dagnet_store::store::errors::ControlError;

/// The target's cache entry, created empty on first use.
pub(crate) fn target_cache<H: NodeStateHost>(
    cache: &NodeStateCache<H>,
    scope: (Uuid, &str),
) -> Arc<TargetCache<H>> {
    held_entry(cache, scope, false)
}

/// Count the hold under the targets lock so a signal cannot evict a reader's or stream's entry.
pub(crate) fn watch_target<H: NodeStateHost>(
    cache: &NodeStateCache<H>,
    scope: (Uuid, &str),
) -> NodeStatesWatch<H> {
    NodeStatesWatch {
        entry: held_entry(cache, scope, true),
    }
}

fn held_entry<H: NodeStateHost>(
    cache: &NodeStateCache<H>,
    (location_id, target): (Uuid, &str),
    watch: bool,
) -> Arc<TargetCache<H>> {
    let mut targets = cache.targets.lock().unwrap_or_else(PoisonError::into_inner);
    let entry = targets
        .entry((location_id, target.to_owned()))
        .or_insert_with(|| Arc::new(TargetCache::new(sha256_hex(target.as_bytes()))));
    if watch {
        entry.watchers.fetch_add(1, Ordering::SeqCst);
    }
    entry.clone()
}

pub(crate) fn held_view<H: NodeStateHost>(entry: &TargetCache<H>) -> Option<Arc<TargetView<H>>> {
    entry
        .view
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Return the hold with the view so a late signal cannot evict the entry while the reader builds its response.
pub(crate) async fn current_view<H: NodeStateHost>(
    cache: &NodeStateCache<H>,
    scope: (Uuid, &str),
    expected: Option<Option<Uuid>>,
) -> Result<(Arc<TargetView<H>>, NodeStatesWatch<H>), ControlError> {
    let hold = watch_target(cache, scope);
    let entry = &hold.entry;
    let usable = |view: &Arc<TargetView<H>>| {
        expected.is_none_or(|snapshot_id| view.catalog.snapshot_id == snapshot_id)
    };
    if let Some(view) = held_view(entry).filter(usable) {
        return Ok((view, hold));
    }
    let view = {
        let _refreshing = entry.refresh.lock().await;
        match held_view(entry).filter(usable) {
            Some(view) => view,
            None => refresh_view(cache, scope, (entry, false)).await?,
        }
    };
    Ok((view, hold))
}

/// Replace the view when states or the host's extra differ and push the difference, or an empty one when `announced`; a new extra is pushed as `full`, so clients read it with the states. The caller holds `entry.refresh`.
pub(crate) async fn refresh_view<H: NodeStateHost>(
    cache: &NodeStateCache<H>,
    (location_id, target): (Uuid, &str),
    (entry, announced): (&TargetCache<H>, bool),
) -> Result<Arc<TargetView<H>>, ControlError> {
    let previous = held_view(entry);
    let (catalog, states, extra) =
        H::read_target(&cache.store, (location_id, target), previous.clone()).await?;
    let previous_version = previous.as_ref().map_or(0, |previous| previous.version);
    let changed = match &previous {
        Some(previous)
            if previous.catalog.snapshot_id == catalog.snapshot_id && *previous.extra == extra =>
        {
            Some(changed_states(&previous.states, &states))
        }
        _ => None,
    };
    let changed = changed.filter(|rows| rows.len() <= MAX_PUSHED_NODE_STATES);
    let cursor = previous
        .as_ref()
        .and_then(|view| view.check_cursor.as_ref());
    let checks = H::changed_checks(
        &cache.store,
        (location_id, target),
        cursor,
        changed.as_ref(),
    )
    .await?;
    let same_checks =
        cursor == checks.cursor.as_ref() && checks.rows.as_ref().is_none_or(Vec::is_empty);
    let (view, notice) = match (previous, changed) {
        (Some(previous), Some(changed)) if changed.is_empty() && same_checks => {
            let notice = announced.then(|| ChangeNotice {
                version: Some(previous.version),
                ..state_notice(target, previous.version, Some(changed))
            });
            (previous, notice)
        }
        (previous, changed) => {
            let notice = (announced || previous.is_some())
                .then(|| state_notice(target, previous_version, changed));
            let view = Arc::new(TargetView {
                version: previous_version + 1,
                check_cursor: checks.cursor,
                catalog,
                states: Arc::new(states),
                extra: Arc::new(extra),
                states_body: Default::default(),
            });
            *entry.view.write().unwrap_or_else(PoisonError::into_inner) = Some(view.clone());
            (view, notice)
        }
    };
    if let Some(mut notice) = notice {
        let data = serde_json::to_string(&notice)
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
        let mut person_data = None;
        if notice.full.is_none()
            && let Some(rows) = checks
                .rows
                .filter(|rows| rows.len() <= MAX_PUSHED_NODE_STATES)
        {
            notice.checks = Some(rows);
            person_data = Some(
                serde_json::to_string(&notice)
                    .map_err(|error| ControlError::Invalid(error.to_string()))?
                    .into(),
            );
        }
        let _ = cache.updates.send(NodeStatusUpdate {
            location_id,
            target_hash: entry.target_hash.clone(),
            data: data.into(),
            person_data,
        });
    }
    Ok(view)
}

/// The next version's event: the changed `states`, or `full` when they are not pushed.
fn state_notice<S>(
    target: &str,
    previous_version: u64,
    states: Option<BTreeMap<String, S>>,
) -> ChangeNotice<S> {
    ChangeNotice {
        topic: format!("node_status:{target}"),
        version: Some(previous_version + 1),
        previous_version: Some(previous_version),
        full: states.is_none().then_some(true),
        checks: None,
        states,
    }
}

/// Nodes whose state differs, including nodes new to the map.
fn changed_states<S: Clone + PartialEq>(
    previous: &BTreeMap<String, S>,
    current: &BTreeMap<String, S>,
) -> BTreeMap<String, S> {
    current
        .iter()
        .filter(|(key, state)| previous.get(*key) != Some(*state))
        .map(|(key, state)| (key.clone(), state.clone()))
        .collect()
}

/// Mark the target changed and start its debounced refresh unless one is already pending; only a target a store signal named announces an unchanged refresh.
pub(crate) fn schedule_refresh<H: NodeStateHost>(
    cache: &NodeStateCache<H>,
    refreshes: &mut tokio::task::JoinSet<Option<ControlError>>,
    ((location_id, target), entry): HeldTarget<H>,
) {
    entry.dirty.store(true, Ordering::SeqCst);
    if entry.scheduled.swap(true, Ordering::SeqCst) {
        return;
    }
    let cache = cache.clone();
    refreshes.spawn(async move {
        let mut failure: Option<ControlError> = None;
        loop {
            tokio::time::sleep(crate::node_states::constants::NODE_STATES_DEBOUNCE).await;
            entry.dirty.store(false, Ordering::SeqCst);
            let announced: bool = entry.announce.swap(false, Ordering::SeqCst);
            {
                let _refreshing = entry.refresh.lock().await;
                if let Err(error) =
                    refresh_view(&cache, (location_id, &target), (&entry, announced)).await
                {
                    failure = Some(error);
                }
            }
            entry.scheduled.store(false, Ordering::SeqCst);
            if !entry.dirty.load(Ordering::SeqCst) || entry.scheduled.swap(true, Ordering::SeqCst) {
                return failure;
            }
        }
    });
}
