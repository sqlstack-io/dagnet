//! Read immutable definitions for a named snapshot run, never the scheduled job tables.
use crate::api::models::DefaultRole;
use crate::declarations::_helpers::job_detail::job_detail;
use crate::declarations::_helpers::reads::{snapshot_manifest, snapshot_providers};
use crate::declarations::constants::PROVIDERS_DOCUMENT;
use crate::declarations::models::{NamedProject, ServerJobConcurrencyCaps, StoredJob};
use crate::declarations::types::PublishedReadHost;
use crate::runs::models::RunKind;
use crate::runs::types::{RunHost, SelectionHost};
use crate::scheduler::constants::MANIFEST_DOCUMENT;
use crate::scheduler::models::AssetRunHost;
use crate::snapshots::main::authorized_named_snapshot::authorized_named_snapshot;
use crate::snapshots::main::read_snapshot_documents::read_snapshot_documents;
use dagnet_auth::credentials::models::AuditContext;
use dagnet_store::snapshots::models::Target;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlStore;
use uuid::Uuid;

pub async fn read_named_project(
    store: &ControlStore,
    credentials: (&AuditContext, Uuid),
    (target, name): (&Target, &str),
    (default_role, caps): (DefaultRole, &ServerJobConcurrencyCaps),
) -> Result<NamedProject, ControlError> {
    let (tx, snapshot_id, _) =
        authorized_named_snapshot(store, credentials, (target, name), default_role).await?;
    let (tx, definitions) = AssetRunHost::definitions(tx, snapshot_id).await?;
    let (tx, declarations) = AssetRunHost::declarations(tx, snapshot_id).await?;
    let (tx, documents) = read_snapshot_documents(
        tx,
        snapshot_id,
        Some(&[MANIFEST_DOCUMENT, PROVIDERS_DOCUMENT]),
    )
    .await?;
    let (nodes, states) =
        crate::scheduler::main::named_catalog::named_catalog(tx, snapshot_id, (target, name))
            .await?;
    let manifest = snapshot_manifest(documents.get(MANIFEST_DOCUMENT))?;
    let caps = caps.on((target.location_id, &target.target));
    let stored: Vec<_> = definitions
        .jobs
        .into_iter()
        .map(|(job_key, definition_json)| StoredJob {
            job_key,
            definition_json,
            snapshot_id,
            kind: RunKind::Job,
        })
        .chain(definitions.job_groups.iter().map(|(key, group)| StoredJob {
            job_key: key.clone(),
            definition_json: group.job.clone(),
            snapshot_id,
            kind: RunKind::JobGroup,
        }))
        .collect();
    let jobs: Vec<_> = stored
        .iter()
        .map(|job| {
            job_detail::<AssetRunHost>(
                (job, &stored, &definitions.job_groups),
                (true, None, declarations.jobs.get(&job.job_key).cloned()),
                &caps,
            )
        })
        .collect();
    let publication = (nodes, Default::default());
    let vocabulary = AssetRunHost.vocabulary((snapshot_id, &publication)).await?;
    Ok(NamedProject {
        snapshot_id,
        vocabulary,
        nodes: publication.0,
        states,
        providers: snapshot_providers(
            documents.get(PROVIDERS_DOCUMENT),
            jobs.iter().map(|j| (&j.job_key, &j.selection)),
        )?,
        jobs,
        schedules: manifest.schedules,
        sensors: manifest.sensors,
    })
}
