//! Only the location interprets project code. The server verifies objects and stores metadata.
use crate::api::main::machine::require_location::require_location;
use crate::api::main::transport::_private_cache_control::private_cache_control;
use crate::api::models::{
    BundlePath, CompilePath, PublicationApproval, PublicationGrant, PublicationPath, Publisher,
};
use crate::api::types::PublicationTargets;
use crate::declarations::{
    constants::{
        COMPILED_SOURCES, DECLARATIONS_DOCUMENT, PROVIDERS_DOCUMENT, SOURCE_DOCUMENT_PREFIX,
        SOURCE_LINES_DOCUMENT,
    },
    main::{
        compile_asset_groups::compile_asset_groups, publish_calendars::publish_calendars,
        publish_jobs::publish_jobs, publish_schedules::publish_schedules,
        validate_triggers::validate_triggers,
    },
    models::{
        AssetDeclarations, AssetDefinitions, CompiledSources, ProviderRecord, PublishedDeclarations,
    },
};
use crate::platform::models::SnapshotRecord;
use crate::run_output::main::receive_bundle::receive_bundle;
use axum::{
    Extension, Json,
    body::Bytes,
    extract::{Path, Request, State},
    http::StatusCode,
    middleware::Next,
    response::Response,
};
use dagnet_api::api::errors::ApiError;
use dagnet_auth::credentials::models::TokenIdentity;
use dagnet_core::{
    digest::main::sha256_hex::sha256_hex,
    snapshot::{
        main::canonical_bytes::canonical_bytes,
        models::{NodeContent, PreparedNode, PreparedSnapshot},
    },
};
use dagnet_store::snapshots::{
    constants::DEFAULT,
    main::{
        complete_publication::complete_publication, pending_publication::pending_publication,
        publication_status::publication_status, queue_publication::queue_publication,
    },
    models::{Source, Target},
};
use dagnet_store::store::{
    errors::ControlError, main::compress::compress, models::ControlStore, types::Row,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(crate) async fn resolve_location(
    store: &ControlStore,
    input: &str,
) -> Result<Uuid, ControlError> {
    if let Ok(id) = Uuid::parse_str(input) {
        return Ok(id);
    }
    dagnet_auth::credentials::main::locations::location_named::location_named(store, input)
        .await?
        .ok_or_else(|| ControlError::Invalid("Expected an active location name or UUID".into()))
}

pub(crate) async fn authorize(
    State((store, key_prefix)): State<(ControlStore, &'static str)>,
    (Path(path), Extension(targets)): (Path<PublicationPath>, Extension<PublicationTargets>),
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let grant = request.extensions().get::<PublicationGrant>();
    let location_id = resolve_location(&store, &path.location_id).await?;
    let mut publisher = Publisher(None);
    let allowed = if let Some(secret) = crate::api::main::transport::_single_header::single_header(
        request.headers(),
        "authorization",
    )
    .and_then(|v| v.strip_prefix("Publication "))
    {
        if let Some(row) = crate::api::_helpers::browser::approvals::lookup(&store, secret)
            .await?
            .filter(|row| {
                path.name == DEFAULT
                    && row.location_id == location_id
                    && row.target == path.target
                    && row.approved_by.is_some()
            })
        {
            request.extensions_mut().insert(row);
            true
        } else {
            false
        }
    } else if crate::api::main::browser::_session_header::session_header(request.headers()) {
        publisher.0 = request
            .extensions()
            .get::<dagnet_auth::credentials::models::SessionIdentity>()
            .map(|identity| identity.principal_id);
        path.name != DEFAULT && publisher.0.is_some()
    } else if request
        .headers()
        .contains_key(axum::http::header::AUTHORIZATION)
    {
        use dagnet_auth::credentials::{
            main::service_keys::{
                check_key::check_key, record_service_key_use::record_service_key_use,
            },
            models::ServiceKeyCheck,
        };
        let now = chrono::Utc::now();
        if path.name == DEFAULT
            && let Some(key) = super::presented_key::presented_key(request.headers(), key_prefix)
            && let ServiceKeyCheck::Accepted(identity) =
                check_key(&store, key, now, Some((location_id, &path.target))).await?
        {
            publisher.0 = Some(identity.principal_id);
            drop(record_service_key_use(&store, identity, now).await);
            true
        } else {
            false
        }
    } else {
        grant.is_some_and(|g| {
            g.location_id == location_id
                && g.target == path.target
                && g.scheduled == (path.name == DEFAULT)
        })
    };
    if !allowed {
        return Err(ApiError{status:StatusCode::FORBIDDEN,message:"Publishing default requires confirmation or a publish-only service key. Other names require sign-in.".into(),decision_id:None,code:None,field:None,cause:None});
    }
    let target = scope(&targets, location_id, path.target)?;
    target.key(&path.name)?;
    request.extensions_mut().insert(publisher);
    request.extensions_mut().insert(target);
    let mut response = next.run(request).await;
    private_cache_control(&mut response);
    Ok(response)
}

fn scope(
    targets: &PublicationTargets,
    location_id: Uuid,
    target: String,
) -> Result<Target, ControlError> {
    let settings = targets
        .get(&target)
        .ok_or_else(|| crate::api::main::transport::missing_store::missing_store(&target))?;
    Ok(Target {
        location_id,
        target,
        allow_named_snapshots: settings.allow_named_snapshots,
    })
}

pub(crate) async fn bundle(
    (method, Path(path)): (axum::http::Method, Path<BundlePath>),
    (Extension(target), Extension(targets)): (Extension<Target>, Extension<PublicationTargets>),
    approval: Option<Extension<PublicationApproval>>,
    bytes: Bytes,
) -> Result<Json<bool>, ApiError> {
    if let Some(Extension(row)) = approval
        && (row.snapshot_id.is_some()
            || row.checkout.source.code_hash != path.digest
            || row.checkout.source.size != path.size)
    {
        return Err(ControlError::Invalid("Bundle does not match confirmation".into()).into());
    }
    Ok(Json(
        receive_bundle(
            &targets[&target.target].objects,
            (&path.digest, path.size),
            (method == axum::http::Method::PUT).then_some(bytes),
        )
        .await?
        .is_some(),
    ))
}

pub(crate) async fn submit(
    (State(store), Path(path)): (State<ControlStore>, Path<PublicationPath>),
    (Extension(target), Extension(publisher)): (Extension<Target>, Extension<Publisher>),
    (Extension(targets), approval): (
        Extension<PublicationTargets>,
        Option<Extension<PublicationApproval>>,
    ),
    Json(mut source): Json<Source>,
) -> Result<Json<Uuid>, ApiError> {
    let flow = if let Some(Extension(row)) = approval {
        if row.snapshot_id.is_some()
            || row.checkout.source.code_hash != source.code_hash
            || row.checkout.source.size != source.size
        {
            return Err(ControlError::Invalid("Request does not match confirmation".into()).into());
        }
        source = row.checkout.source;
        Some(row.flow_id)
    } else {
        None
    };
    let _guard =
        dagnet_store::snapshots::main::bundle_guard::bundle_guard(&store, &source.code_hash, false)
            .await?
            .ok_or_else(|| {
                ControlError::Invalid("Bundle cleanup in progress. Retry publication.".into())
            })?;
    (source.uri, source.etag) = receive_bundle(
        &targets[&target.target].objects,
        (&source.code_hash, source.size),
        None,
    )
    .await?
    .ok_or_else(|| {
        ControlError::Invalid("Upload the snapshot bundle before requesting compilation".into())
    })?;
    Ok(Json(
        queue_publication(&store, (&target, &path.name), &source, (flow, publisher.0)).await?,
    ))
}

pub(crate) async fn status(
    State(store): State<ControlStore>,
    Path(path): Path<CompilePath>,
    Extension(target): Extension<Target>,
    approval: Option<Extension<PublicationApproval>>,
) -> Result<Json<Option<Row>>, ApiError> {
    if approval.is_some_and(|Extension(row)| row.snapshot_id != Some(path.id)) {
        return Err(ControlError::Invalid("Request does not match confirmation".into()).into());
    }
    Ok(Json(
        publication_status(&store, &target, &path.name, path.id).await?,
    ))
}

pub(crate) async fn uploads(
    Path((location, target)): Path<(Uuid, String)>,
    Extension(identity): Extension<TokenIdentity>,
    Extension(targets): Extension<PublicationTargets>,
) -> Result<Json<bool>, ApiError> {
    require_location(&identity, location)?;
    Ok(Json(targets.contains_key(&target)))
}

pub(crate) async fn pending(
    State(store): State<ControlStore>,
    Path((location, target)): Path<(Uuid, String)>,
    Extension(identity): Extension<TokenIdentity>,
    Extension(targets): Extension<PublicationTargets>,
) -> Result<Json<Option<Row>>, ApiError> {
    require_location(&identity, location)?;
    Ok(Json(
        pending_publication(&store, &scope(&targets, location, target)?).await?,
    ))
}

pub(crate) async fn calendar_poll(
    State(store): State<ControlStore>,
    Path((location, target)): Path<(Uuid, String)>,
    Extension(identity): Extension<TokenIdentity>,
    Json(session): Json<Uuid>,
) -> Result<Json<Option<Value>>, ApiError> {
    require_location(&identity, location)?;
    Ok(Json(
        crate::calendars::main::poll_calendar::poll_calendar(&store, (location, &target), session)
            .await?,
    ))
}

pub(crate) async fn calendar_complete(
    State(store): State<ControlStore>,
    Path((location, target)): Path<(Uuid, String)>,
    Extension(identity): Extension<TokenIdentity>,
    Json(reply): Json<crate::calendars::models::CalendarReply>,
) -> Result<Json<String>, ApiError> {
    require_location(&identity, location)?;
    Ok(Json(
        crate::calendars::main::complete_calendar::complete_calendar(
            &store,
            (location, &target),
            reply,
        )
        .await?,
    ))
}

pub(crate) async fn poll(
    State(store): State<ControlStore>,
    Path((location, target)): Path<(Uuid, String)>,
    (Extension(identity), Extension(targets)): (
        Extension<TokenIdentity>,
        Extension<PublicationTargets>,
    ),
    Json(session): Json<Uuid>,
) -> Result<Json<Option<Value>>, ApiError> {
    require_location(&identity, location)?;
    let target = scope(&targets, location, target)?;
    Ok(Json(
        crate::sensors::main::poll_sensor::poll_sensor(&store, (location, &target.target), session)
            .await?,
    ))
}

pub(crate) async fn answer(
    State(store): State<ControlStore>,
    Path((location, target, id)): Path<(Uuid, String, Uuid)>,
    (Extension(identity), Extension(targets)): (
        Extension<TokenIdentity>,
        Extension<PublicationTargets>,
    ),
    Json(answer): Json<crate::sensors::models::SensorAnswer>,
) -> Result<Json<bool>, ApiError> {
    require_location(&identity, location)?;
    let target = scope(&targets, location, target)?;
    let rows:Vec<Value>=dagnet_store::store::main::read_records::read_records(&store,"SELECT request_id FROM {prefix}location_work WHERE location_id=$1 AND target=$2 AND request_id=$3",vec![dagnet_store::store::models::Parameter::Id(location),dagnet_store::store::models::Parameter::Text(target.target),dagnet_store::store::models::Parameter::Id(id)]).await?;
    if rows.is_empty() {
        return Err(ControlError::Fenced(None).into());
    }
    Ok(Json(
        crate::platform::main::work::complete_location_work::complete_location_work::<
            crate::sensors::models::SensorWork,
        >(&store, (location, id), (&answer, &()))
        .await?,
    ))
}

pub(crate) async fn complete(
    State(store): State<ControlStore>,
    (Path(path), Path(request)): (Path<PublicationPath>, Path<CompilePath>),
    (Extension(identity), Extension(targets)): (
        Extension<TokenIdentity>,
        Extension<PublicationTargets>,
    ),
    Json(outcome): Json<Result<Value, String>>,
) -> Result<Json<Option<i64>>, ApiError> {
    let location_id = resolve_location(&store, &path.location_id).await?;
    require_location(&identity, location_id)?;
    let target = scope(&targets, location_id, path.target)?;
    target.key(&path.name)?;
    Ok(Json(
        finish(&store, (&target, &path.name, request.id), outcome).await?,
    ))
}

pub(crate) async fn finish(
    store: &ControlStore,
    (target, name, id): (&Target, &str, Uuid),
    outcome: Result<Value, String>,
) -> Result<Option<i64>, ControlError> {
    let scheduled = name == DEFAULT;
    let prepared = match outcome {
        Ok(graph) => tokio::task::spawn_blocking(move || prepare(graph, scheduled))
            .await
            .map_err(ControlError::from)?
            .map_err(|e| e.to_string()),
        Err(message) => Err(message),
    };
    let (prepared, declarations) = match prepared {
        Ok((snapshot, declarations)) => (Ok(snapshot), declarations),
        Err(message) => (Err(message), AssetDeclarations::default()),
    };
    let digest = prepared
        .as_ref()
        .map(|p| p.manifest_digest.clone())
        .unwrap_or_default();
    let target_name = target.target.clone();
    complete_publication(
        store,
        (target, name, id),
        prepared.as_ref().map_err(String::as_str),
        |mut tx, generation| async move {
            tx.changes.insert(crate::changes::models::Change::Snapshot(
                target.location_id,
                target_name.clone(),
            ));
            if !scheduled {
                return Ok(tx);
            }
            let snapshot = SnapshotRecord {
                snapshot_id: id,
                location_id: target.location_id,
                target: target_name,
                generation,
                manifest_digest: digest,
                published_at: tx.now,
            };
            let tx = crate::access::main::publish_custom_roles::publish_custom_roles(
                tx,
                &snapshot,
                declarations.roles,
            )
            .await?;
            let tx = publish_jobs(tx, &snapshot, &declarations.jobs, &declarations.groups).await?;
            let (tx, dropped) = if declarations.calendar_renewals.is_empty() {
                publish_schedules(tx, &snapshot, declarations.schedules).await?
            } else {
                publish_calendars(
                    tx,
                    &snapshot,
                    (declarations.schedules, declarations.calendar_renewals),
                )
                .await?
            };
            if !dropped.is_empty() {
                return Err(ControlError::Invalid(
                    "Cannot discard pending calendar ticks".into(),
                ));
            }
            crate::sensors::main::publish_sensors::publish_sensors(
                tx,
                &snapshot,
                &declarations.sensors,
            )
            .await
            .map(|(tx, _)| tx)
        },
    )
    .await
}

/// New publications require current field names even when stored snapshots use older names.
fn prepare(
    mut graph: Value,
    scheduled: bool,
) -> Result<(PreparedSnapshot, AssetDeclarations), ControlError> {
    let invalid = || ControlError::Invalid("Expected a compiled asset graph".into());
    if !scheduled {
        graph.as_object_mut().ok_or_else(invalid)?.remove("roles");
    }
    let mut nodes: BTreeMap<String, PreparedNode> = BTreeMap::new();
    for node in graph["nodes"].as_array().ok_or_else(invalid)? {
        let key = node["id"].as_str().ok_or_else(invalid)?;
        let kind = node["kind"].as_str().ok_or_else(invalid)?;
        let content = NodeContent::new(kind, node, BTreeMap::new()).map_err(|_| invalid())?;
        let prepared = PreparedNode {
            kind: kind.into(),
            hash: sha256_hex(&content.definition),
            definition: compress(&content.definition)?,
            sources: BTreeMap::new(),
        };
        if nodes.insert(key.to_owned(), prepared).is_some() {
            return Err(invalid());
        }
    }
    if nodes.is_empty() {
        return Err(invalid());
    }
    let providers = providers_document(
        graph
            .as_object_mut()
            .ok_or_else(invalid)?
            .remove(PROVIDERS_DOCUMENT),
        &nodes,
    )?;
    let sources = source_documents(
        graph
            .as_object_mut()
            .ok_or_else(invalid)?
            .remove(COMPILED_SOURCES),
        &nodes,
    )?;
    let published = graph
        .as_object_mut()
        .ok_or_else(invalid)?
        .remove(DECLARATIONS_DOCUMENT);
    for section in ["jobs", "job_groups"] {
        if let Some(entries) = graph[section].as_object() {
            for (name, entry) in entries {
                if entry.get("pools").is_some() {
                    return Err(ControlError::Invalid(format!(
                        "Unknown field `{section}.{name}.pools`. Use `job_concurrency_limits` instead."
                    )));
                }
            }
        }
    }
    let bytes = canonical_bytes(&graph).map_err(|_| invalid())?;
    let manifest_digest = sha256_hex(&bytes);
    let mut declarations =
        AssetDeclarations::deserialize(&graph).map_err(|e| ControlError::Invalid(e.to_string()))?;
    declarations.roles = crate::access::main::decode_roles::decode_roles(graph.get("roles"))?;
    for grant in declarations.roles.values().flatten() {
        if grant.resolved_nodes.keys().ne(grant.nodes.iter())
            || grant
                .resolved_nodes
                .values()
                .flatten()
                .any(|key| !nodes.contains_key(key))
        {
            return Err(ControlError::Invalid(
                "Role selectors must resolve to known snapshot nodes".into(),
            ));
        }
    }
    for (name, job) in &declarations.jobs {
        if name.trim().is_empty()
            || job.description.trim().is_empty()
            || job.selection.is_empty()
            || job.selection.iter().any(|key| !nodes.contains_key(key))
        {
            return Err(ControlError::Invalid(format!(
                "Job {name} needs a description and a selection of known nodes"
            )));
        }
    }
    for (name, sensor) in &declarations.sensors {
        if let Some(condition) = &sensor.when {
            if condition["kind"] != crate::sensors::constants::RUN_EVENT {
                return Err(ControlError::Invalid(format!(
                    "Sensor {name} requires polling or run_event; unsupported condition {}",
                    condition["kind"]
                )));
            }
            if !condition["job"]
                .as_str()
                .is_some_and(|key| declarations.jobs.contains_key(key))
                || !condition["kinds"]
                    .as_array()
                    .is_some_and(|kinds| !kinds.is_empty())
            {
                return Err(ControlError::Invalid(format!(
                    "Sensor {name} needs a known job and run event kinds"
                )));
            }
        }
        if name.trim().is_empty()
            || sensor.description.trim().is_empty()
            || sensor.function.trim().is_empty()
            || sensor.timeout_seconds.get() > crate::sensors::constants::MAX_SENSOR_TIMEOUT_SECONDS
        {
            return Err(ControlError::Invalid(format!("Invalid sensor {name}")));
        }
    }
    let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for edge in graph["edges"].as_array().into_iter().flatten() {
        if let (Some(from), Some(to)) = (edge["from_id"].as_str(), edge["to_id"].as_str()) {
            deps.entry(to.to_owned())
                .or_default()
                .insert(from.to_owned());
        }
    }
    declarations.groups = compile_asset_groups(&declarations, &deps)?;
    validate_triggers(&declarations.schedules, |key| {
        declarations.jobs.contains_key(key) || declarations.groups.contains_key(key)
    })?;
    for (name, renewal) in &declarations.calendar_renewals {
        let trigger = declarations.schedules.get(name).ok_or_else(|| {
            ControlError::Invalid("Calendar renewal requires a declared schedule".into())
        })?;
        renewal.validate(trigger)?;
    }
    let published = declarations_document(published, &declarations)?;
    let definitions = canonical_bytes(&serde_json::json!(AssetDefinitions {
        jobs: declarations.jobs.clone(),
        job_groups: declarations.groups.clone(),
    }))
    .map_err(|_| invalid())?;
    let mut documents: BTreeMap<String, (String, Vec<u8>)> = [
        (
            crate::scheduler::constants::MANIFEST_DOCUMENT.into(),
            (manifest_digest.clone(), compress(&bytes)?),
        ),
        (
            crate::scheduler::constants::DEFINITIONS_DOCUMENT.into(),
            (sha256_hex(&definitions), compress(&definitions)?),
        ),
    ]
    .into();
    if let Some(providers) = providers {
        documents.insert(
            PROVIDERS_DOCUMENT.into(),
            (sha256_hex(&providers), compress(&providers)?),
        );
    }
    if let Some(published) = published {
        documents.insert(
            DECLARATIONS_DOCUMENT.into(),
            (sha256_hex(&published), compress(&published)?),
        );
    }
    for (kind, body) in sources {
        documents.insert(kind, (sha256_hex(&body), compress(&body)?));
    }
    Ok((
        PreparedSnapshot {
            nodes,
            documents,
            manifest_digest,
        },
        declarations,
    ))
}

/// The `declarations` document the compiled graph carries, outside its manifest; refused when it names a job, group or trigger the snapshot lacks, or a source that starts on line 0.
fn declarations_document(
    published: Option<Value>,
    declarations: &AssetDeclarations,
) -> Result<Option<Vec<u8>>, ControlError> {
    let Some(published) = published else {
        return Ok(None);
    };
    let refused = |what: String| ControlError::Invalid(format!("declarations document: {what}"));
    let published = PublishedDeclarations::deserialize(published)
        .map_err(|error| refused(error.to_string()))?;
    for (key, source) in &published.jobs {
        if !declarations.jobs.contains_key(key) && !declarations.groups.contains_key(key) {
            return Err(refused(format!("names unknown job {key}")));
        }
        if source.line == 0 {
            return Err(refused(format!("{key} starts on line 0")));
        }
    }
    for (name, source) in &published.triggers {
        if !declarations.schedules.contains_key(name) && !declarations.sensors.contains_key(name) {
            return Err(refused(format!("names unknown trigger {name}")));
        }
        if source.line == 0 {
            return Err(refused(format!("{name} starts on line 0")));
        }
    }
    canonical_bytes(&serde_json::json!(published))
        .map(Some)
        .map_err(|_| refused("encoding".into()))
}

/// The `providers` document the compiled graph carries, outside its manifest so a setting's unset flag doesn't change the graph's digest; refused when a provider names a node the snapshot lacks.
fn providers_document(
    providers: Option<Value>,
    nodes: &BTreeMap<String, PreparedNode>,
) -> Result<Option<Vec<u8>>, ControlError> {
    let Some(providers) = providers else {
        return Ok(None);
    };
    let rows = Vec::<ProviderRecord>::deserialize(&providers)
        .map_err(|error| ControlError::Invalid(format!("providers document: {error}")))?;
    if let Some(key) = rows
        .iter()
        .flat_map(|row| &row.nodes)
        .find(|key| !nodes.contains_key(*key))
    {
        return Err(ControlError::Invalid(format!(
            "providers document names unknown node {key}"
        )));
    }
    canonical_bytes(&serde_json::json!({ PROVIDERS_DOCUMENT: rows }))
        .map(Some)
        .map_err(|_| ControlError::Invalid("providers document".into()))
}

/// The compiled sources as a `source_lines` document and one `source:<path>` document per file, kept outside the manifest.
pub(crate) fn source_documents(
    sources: Option<Value>,
    nodes: &BTreeMap<String, PreparedNode>,
) -> Result<Vec<(String, Vec<u8>)>, ControlError> {
    let Some(sources) = sources else {
        return Ok(Vec::new());
    };
    let refused = |what: String| ControlError::Invalid(format!("sources document: {what}"));
    let sources =
        CompiledSources::deserialize(sources).map_err(|error| refused(error.to_string()))?;
    for (key, lines) in &sources.nodes {
        if !nodes.contains_key(key) {
            return Err(refused(format!("names unknown node {key}")));
        }
        let Some(text) = sources.files.get(&lines.path) else {
            return Err(refused(format!(
                "{key} names file {} it didn't send",
                lines.path
            )));
        };
        let count = text.lines().count();
        if lines.line == 0 || lines.end_line < lines.line || lines.end_line as usize > count {
            return Err(refused(format!(
                "{key}'s lines {}-{} fall outside {}",
                lines.line, lines.end_line, lines.path
            )));
        }
    }
    let mut documents = Vec::with_capacity(sources.files.len() + 1);
    documents.push((
        SOURCE_LINES_DOCUMENT.to_owned(),
        canonical_bytes(&serde_json::json!({ SOURCE_LINES_DOCUMENT: sources.nodes }))
            .map_err(|_| refused("lines".into()))?,
    ));
    for (path, text) in sources.files {
        let body = canonical_bytes(&serde_json::json!({ "text": text }))
            .map_err(|_| refused(path.clone()))?;
        documents.push((format!("{SOURCE_DOCUMENT_PREFIX}{path}"), body));
    }
    Ok(documents)
}
