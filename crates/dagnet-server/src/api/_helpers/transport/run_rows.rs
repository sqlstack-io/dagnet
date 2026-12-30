//! The runs list. A shared read never contains a person's masking decision.

use crate::access::main::listing_read::listing_read;
use crate::api::models::{ChangeFeed, DefaultRole};
use crate::api::types::PersonAction;
use crate::changes::models::ChangeTopic;
use crate::changes::types::ChangeMessage;
use crate::runs::main::history::list_run_page::list_run_page;
use crate::runs::models::{HeldRunPage, RunPage, RunRowQuery};
use crate::runs::types::RunReadHost;
use crate::scheduler::models::AssetRunRecord;
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::access::types::AmbientGrant;
use dagnet_auth::credentials::models::{AuditContext, AuthenticatedPerson};
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::broadcast::error::TryRecvError;
use uuid::Uuid;

type Pages<R> = Arc<Mutex<VecDeque<HeldRunPage<R>>>>;
type Slot<R> = Arc<tokio::sync::Mutex<Option<RunPage<R>>>>;
type PageRequest = (Path<(Uuid, String)>, Query<HashMap<String, String>>);
type PageCache<R> = (
    Extension<Pages<R>>,
    Option<Extension<ChangeFeed<ChangeTopic>>>,
);

/// Subscribe before opening the transaction. A change during a read invalidates that slot too.
fn slot<R>(
    pages: &Pages<R>,
    feed: Option<Extension<ChangeFeed<ChangeTopic>>>,
    (location_id, target): (Uuid, &str),
    query: &RunRowQuery,
) -> Slot<R> {
    let Some(Extension(feed)) = feed else {
        return Slot::default();
    };
    let mut pages = pages.lock().unwrap_or_else(PoisonError::into_inner);
    let hash = sha256_hex(target.as_bytes());
    if let Some(entry) = pages.iter_mut().find(|entry| {
        entry.location_id == location_id && entry.target == target && entry.query == *query
    }) {
        loop {
            match entry.changes.try_recv() {
                Err(TryRecvError::Empty) => return entry.page.clone(),
                Ok(ChangeMessage::Changed {
                    location_id: id,
                    target_hash,
                    ..
                }) if id != location_id || target_hash != hash => continue,
                _ => {
                    entry.changes = feed.sender.subscribe();
                    entry.page = Slot::default();
                    return entry.page.clone();
                }
            }
        }
    }
    let page = Slot::default();
    pages.push_front(HeldRunPage {
        location_id,
        target: target.into(),
        query: query.clone(),
        changes: feed.sender.subscribe(),
        page: page.clone(),
    });
    pages.truncate(16);
    page
}

fn copy_page<H: RunReadHost>(page: &RunPage<H::Record>) -> Option<RunPage<H::Record>> {
    Some(RunPage {
        stamps: page.stamps.clone(),
        runs: H::copy_run_page(&page.runs)?,
        unreadable: page.unreadable.clone(),
        children: page.children.clone(),
        counts: page.counts.clone(),
        next_cursor: page.next_cursor.clone(),
    })
}

#[utoipa::path(get, path = "/api/control/locations/{location_id}/targets/{target}/runs/page", operation_id = "listPersonRunPage",
    params(("location_id" = Uuid, Path), ("target" = String, Path),
        ("query" = Option<String>, Query, description = "JSON object with tab, filter, since, until, includeChildren, parentRunId, cursor and limit (default 50, maximum 1000). Continue with next_cursor.")),
    responses((status = 200, body = RunPage<AssetRunRecord>, description = "Filtered runs newest first, with active and queued counts from the newest window before the tab filter"),
        (status = 400, description = "Invalid filter or cursor"),
        (status = 401, description = "Session rejected"),
        (status = 403, body = dagnet_api::api::models::ApiErrorBody)), security(("session" = []), ("cliSession" = [])))]
pub(crate) async fn run_rows<A: PersonAction, H: RunReadHost>(
    (State(store), Extension(context)): (State<ControlStore>, Extension<AuditContext>),
    (Extension(default_role), Extension(AuthenticatedPerson(principal, _))): (
        Extension<DefaultRole>,
        Extension<AuthenticatedPerson>,
    ),
    (Path((location_id, target)), Query(options)): PageRequest,
    (Extension(pages), feed): PageCache<H::Record>,
) -> Result<Json<RunPage<H::Record>>, ApiError>
where
    DefaultRole: AmbientGrant<A>,
    H::Record: 'static,
{
    let query: RunRowQuery =
        serde_json::from_str(options.get("query").map_or("{}", String::as_str))
            .map_err(|error| ControlError::Invalid(error.to_string()))?;
    if query.filter.node_keys.len() > 1 {
        return Err(ControlError::Invalid("Filter runs by one node at a time".into()).into());
    }
    let scope = (location_id, target.as_str());
    let slot = slot(&pages, feed, scope, &query);
    let mut held = slot.lock().await;
    Ok(Json(
        listing_read::<A, _, _>(
            &store,
            ((&context, principal), default_role),
            scope,
            |mut transaction, nodes| async move {
                if let Some(page) = held.as_ref() {
                    let stamps;
                    (transaction, stamps) = crate::runs::_helpers::state::page::page_stamps::<H>(
                        transaction,
                        scope,
                        &query,
                        page.stamps.iter().map(|stamp| stamp.run_id),
                    )
                    .await?;
                    if stamps != page.stamps {
                        *held = None;
                    }
                }
                let (transaction, mut page) = if let Some(page) =
                    held.as_ref().and_then(copy_page::<H>)
                {
                    (transaction, page)
                } else {
                    let (transaction, page) = list_run_page::<H>(transaction, scope, query).await?;
                    *held = copy_page::<H>(&page);
                    (transaction, page)
                };
                drop(held);
                let (transaction, runs) = H::shown_runs(
                    transaction,
                    principal,
                    (location_id, scope.1, nodes),
                    page.runs,
                )
                .await?;
                page.runs = runs;
                Ok((transaction, page))
            },
        )
        .await?,
    ))
}
