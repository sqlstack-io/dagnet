//! A remote host must still own its session and grant at every inventory update.

use crate::access::models::Action;
use crate::api::_helpers::machine::release::{client_release, release_mismatch, release_refusal};
use crate::api::_helpers::machine::unauthorized::unauthorized;
use crate::api::_helpers::transport::{
    presented_key::presented_key, publications::resolve_location,
};
use crate::api::constants::STANDALONE_LOGIN_PAGE;
use crate::api::main::transport::_private_cache_control::private_cache_control;
use crate::api::models::{
    DefaultRole, MachineRelease, RemoteProcess, WorkerPoll, WorkerRegistration,
};
use crate::api::types::{PublicationTargets, RemoteProcesses, WorkerDispatch};
use crate::runs::main::claims::commit_claim::commit_claim;
use crate::scheduler::models::AssetClaim;
use axum::{
    Extension, Json,
    extract::{Path, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use chrono::TimeDelta;
use dagnet_api::api::errors::ApiError;
use dagnet_auth::access::{
    main::decisions::authorize_person::authorize_person, models::PermissionScope,
};
use dagnet_auth::credentials::{
    main::{
        audit::append_audit::append_audit,
        service_keys::{
            authenticate_service_key::authenticate_service_key,
            authenticate_worker_session::authenticate_worker_session,
            issue_worker_secret::issue_worker_secret,
        },
    },
    models::{AuditContext, ServiceKeyCheck},
};
use dagnet_control::inventory::main::retire_session::retire_session;
use dagnet_control::inventory::{constants::SESSION_TTL, main::replace_units::replace_units};
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, query::query},
    models::{ControlStore, ControlTransaction, Parameter, TransactionMode},
};
use serde_json::json;
use uuid::Uuid;

async fn authorize(
    tx: ControlTransaction,
    (location, target, principal): (Uuid, &str, Uuid),
    (release, headers, targets): (MachineRelease, &HeaderMap, &PublicationTargets),
) -> Result<(ControlTransaction, AuditContext), ApiError> {
    let client = client_release(headers, release);
    let server = (release.version)();
    if client.as_deref() != server {
        return Err(release_refusal(release_mismatch(
            release.product,
            "sandbox worker",
            client.as_deref(),
            server.unwrap_or("unknown"),
        )));
    }
    let (tx, rows) = query(
        tx,
        "SELECT location_id FROM {prefix}locations WHERE location_id=$1 AND archived_at IS NULL",
        vec![Parameter::Id(location)],
    )
    .await?;
    if rows.is_empty() || !targets.contains_key(target) {
        return Err(unauthorized());
    }
    let context = AuditContext {
        actor: format!("principal:{principal}"),
        granting_role: "none".into(),
        request_id: Uuid::now_v7(),
        ip_address: None,
    };
    let scope = PermissionScope::action(Action::SandboxWorkerConnect, Some((location, target)));
    Ok(authorize_person(tx, (&context, principal), &scope, DefaultRole::None).await?)
}

pub(crate) async fn enroll(
    State(store): State<ControlStore>,
    (Path((name, target)), headers): (Path<(String, String)>, HeaderMap),
    (Extension((release, python)), Extension(targets)): (
        Extension<(MachineRelease, String)>,
        Extension<PublicationTargets>,
    ),
    Json(worker): Json<WorkerRegistration>,
) -> Result<Response, ApiError> {
    let key = presented_key(&headers, STANDALONE_LOGIN_PAGE.browser.key_prefix)
        .ok_or_else(unauthorized)?;
    let ServiceKeyCheck::Accepted(identity) =
        authenticate_service_key(&store, key, chrono::Utc::now()).await?
    else {
        return Err(unauthorized());
    };
    let location = resolve_location(&store, &name).await?;
    let tx = begin(&store, TransactionMode::Write).await?;
    let (tx, context) = authorize(
        tx,
        (location, &target, identity.principal_id),
        (release, &headers, &targets),
    )
    .await?;
    if worker.python_version != python {
        return Err(release_refusal(format!(
            "Sandbox worker uses Python {}, but the server uses Python {python}. Use the same Python major and minor version.",
            worker.python_version
        )));
    }
    if !matches!(
        worker.enforcement.as_str(),
        "hard" | "watchdog" | "admission"
    ) {
        return Err(ControlError::Invalid("Unknown sandbox worker enforcement".into()).into());
    }
    let now = tx.now;
    let expires = now + TimeDelta::seconds(SESSION_TTL.as_secs() as i64);
    let session = Uuid::now_v7();
    let (token, digest) = issue_worker_secret(identity.key_id)?;
    let (tx,keys)=query(tx,"UPDATE {prefix}service_account_keys SET last_used_at=$1 WHERE key_id=$2 AND principal_id=$3 AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at>$1) RETURNING key_id",vec![Parameter::Time(now),Parameter::Id(identity.key_id),Parameter::Id(identity.principal_id)]).await?;
    if keys.is_empty() {
        return Err(unauthorized());
    }
    let tx = retire_session(tx, Some(worker.host_id)).await?;
    let (tx, rows)=query(tx,"INSERT INTO {prefix}sandbox_worker_sessions (session_id,host_id,principal_id,location_id,target,slot_count,enforcement,last_seen_at,expires_at,secret_hash) \
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT (host_id) DO NOTHING RETURNING session_id",
        vec![Parameter::Id(session),Parameter::Id(worker.host_id),Parameter::Id(identity.principal_id),Parameter::Id(location),Parameter::Text(target.clone()),Parameter::Integer(worker.slots.get().into()),Parameter::Text(worker.enforcement),Parameter::Time(now),Parameter::Time(expires),Parameter::Text(digest)]).await?;
    if rows.is_empty() {
        return Err(
            ControlError::Invalid("Sandbox worker host already has a session".into()).into(),
        );
    }
    let tx = replace_units(tx, session, &worker.devices).await?;
    let tx = append_audit(
        tx,
        &context,
        (session, "sandbox_worker.connect"),
        (
            json!({"location_id":location,"target":target}),
            json!(null),
            json!({"host_id":worker.host_id,"session_id":session,"slots":worker.slots}),
        ),
    )
    .await?;
    commit(tx).await?;
    let mut response =
        Json(json!({"session_id":session,"session_token":token,"expires_at":expires}))
            .into_response();
    private_cache_control(&mut response);
    Ok(response)
}

pub(crate) async fn poll(
    State(store): State<ControlStore>,
    (Path((name, target, session)), headers, Extension(processes)): (
        Path<(String, String, Uuid)>,
        HeaderMap,
        Extension<RemoteProcesses>,
    ),
    (Extension((release, _)), Extension(targets), Extension((leadership, caps, timeout))): (
        Extension<(MachineRelease, String)>,
        Extension<PublicationTargets>,
        Extension<WorkerDispatch>,
    ),
    Json(worker): Json<WorkerPoll>,
) -> Result<Response, ApiError> {
    let token = presented_key(&headers, "").ok_or_else(unauthorized)?;
    let location = resolve_location(&store, &name).await?;
    let tx = begin(&store, TransactionMode::Write).await?;
    let (tx, principal) =
        authenticate_worker_session(tx, (location, &target), (session, token)).await?;
    let (tx, context) = authorize(
        tx,
        (location, &target, principal.ok_or_else(unauthorized)?),
        (release, &headers, &targets),
    )
    .await?;
    let now = tx.now;
    let expires = now + TimeDelta::seconds(SESSION_TTL.as_secs() as i64);
    let (tx,rows)=query(tx,"UPDATE {prefix}sandbox_worker_sessions SET last_seen_at=$2,expires_at=$3 WHERE session_id=$1 AND expires_at>$2 RETURNING session_id",vec![Parameter::Id(session),Parameter::Time(now),Parameter::Time(expires)]).await?;
    if rows.is_empty() {
        return Err(unauthorized());
    }
    let tx = replace_units(tx, session, &worker.devices).await?;
    let mut body = json!({"session_id":session,"expires_at":expires});
    let leader = leadership.borrow().clone();
    if let Some(lease) = leader {
        let (tx, mut active) =
            RemoteProcess::take_reports(tx, session, &processes, &worker.reports).await?;
        let (tx, free) = query(
            tx,
            "SELECT session_id FROM {prefix}sandbox_worker_sessions WHERE session_id=$1 \
             AND slot_count>(SELECT COUNT(*) FROM {prefix}runs WHERE sandbox_worker_session_id=$1)",
            vec![Parameter::Id(session)],
        )
        .await?;
        let scope = (location, target.as_str());
        let (tx, claim) = if free.is_empty() {
            (tx, None)
        } else {
            AssetClaim::reserve((tx, &lease), scope, &caps.on(scope), Some(session)).await?
        };
        if let Some(claim) = claim {
            let run_id = claim.request.run_id;
            let claim_id = claim.claim_id;
            let (tx, issued) =
                dagnet_auth::credentials::main::tokens::issue_claim_token::issue_claim_token(
                    tx,
                    &context,
                    (run_id, claim_id),
                    expires,
                )
                .await?;
            commit_claim(tx, &lease, run_id, false).await?;
            if let Some(payload) = claim.launch_inputs((&store, &lease), scope, true).await? {
                let scheduler = crate::scheduler::models::SchedulerState::new(lease.holder)
                    .with_placement_timeout(timeout.as_deref())?;
                body["run_id"] = json!(run_id);
                body["claim_id"] = json!(claim_id);
                body["snapshot_id"] = json!(claim.request.snapshot_id);
                body["run_token"] = json!(issued.bearer);
                body["payload"] = payload;
                RemoteProcess::register(&processes, session, (claim, &body["payload"]), scheduler)?;
            }
        } else {
            commit(tx).await?;
        }
        for (run, report) in worker.reports {
            let mut process = active.remove(&run).ok_or_else(unauthorized)?;
            let answer = process.update((&store, &lease), report).await?;
            if process.process.exit.is_none() {
                processes
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(run, process);
            }
            body["runs"][run.to_string()] = answer;
        }
    } else {
        if !worker.reports.is_empty() {
            return Err(unauthorized());
        }
        commit(tx).await?;
    }
    let mut response = Json(body).into_response();
    private_cache_control(&mut response);
    Ok(response)
}
