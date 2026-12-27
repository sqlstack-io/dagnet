//! What asset projects show of their published jobs, triggers and snapshots.
use crate::declarations::constants::DECLARATIONS_DOCUMENT;
use crate::declarations::models::{JobDefinition, PublishedDeclarations};
use crate::declarations::types::{PublishedGroups, PublishedReadHost};
use crate::scheduler::models::SensorEventChoice;
use crate::scheduler::models::{AssetDocument, AssetRunHost};
use crate::sensors::main::read_trial::read_trial;
use crate::sensors::models::AssetSensor;
use crate::snapshots::main::read_snapshot_documents::read_snapshot_documents;
use dagnet_control::scheduler::models::Schedule;
use dagnet_core::redaction::main::redact_text::redact_text;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

impl PublishedReadHost for AssetRunHost {
    type Trigger = AssetDocument;
    fn schedule(trigger: &AssetDocument) -> Result<Option<Schedule>, ControlError> {
        trigger
            .0
            .get("schedule")
            .map(|schedule| serde_json::from_value(schedule.clone()))
            .transpose()
            .map_err(|error| ControlError::Invalid(format!("stored schedule: {error}")))
    }
    type Sensor = AssetSensor;
    /// Asset sensors are Python functions, which view already shows.
    async fn may_read_sources(
        transaction: ControlTransaction,
        _: Uuid,
        _: (Uuid, &str, BTreeSet<String>),
    ) -> Result<(ControlTransaction, bool), ControlError> {
        Ok((transaction, true))
    }
    /// The snapshot's `declarations` document; empty for snapshots published without it.
    async fn declarations(
        transaction: ControlTransaction,
        snapshot_id: Uuid,
    ) -> Result<(ControlTransaction, PublishedDeclarations), ControlError> {
        let (transaction, mut documents) =
            read_snapshot_documents(transaction, snapshot_id, Some(&[DECLARATIONS_DOCUMENT]))
                .await?;
        let published = match documents.remove(DECLARATIONS_DOCUMENT) {
            Some(document) => serde_json::from_value(document).map_err(|error| {
                ControlError::Invalid(format!("declarations document: {error}"))
            })?,
            None => PublishedDeclarations::default(),
        };
        Ok((transaction, published))
    }
    type Work = Value;
    type ShownWork = AssetDocument;
    fn shown_work(work: &Value) -> AssetDocument {
        AssetDocument(work.clone())
    }
    /// Asset jobs declare no variables; their settings pass through secret redaction.
    type Variables = Vec<AssetDocument>;
    fn shown_settings(
        job: &JobDefinition<Value>,
        _: bool,
    ) -> (BTreeMap<String, Value>, Vec<AssetDocument>) {
        let settings: BTreeMap<String, Value> = job
            .settings
            .iter()
            .map(|(name, value)| {
                let shown = match value {
                    Value::String(text) => Value::String(redact_text(text)),
                    other => other.clone(),
                };
                (name.clone(), shown)
            })
            .collect();
        (settings, Vec::new())
    }
    async fn groups(
        transaction: ControlTransaction,
        snapshot_id: Uuid,
    ) -> Result<(ControlTransaction, PublishedGroups<Value>), ControlError> {
        let (transaction, definitions) =
            <AssetRunHost as crate::runs::types::RunHost>::definitions(transaction, snapshot_id)
                .await?;
        Ok((transaction, definitions.job_groups))
    }
    /// Assets have no cursors.
    async fn cursor_type(
        transaction: ControlTransaction,
        _: Uuid,
        _: &BTreeSet<String>,
    ) -> Result<(ControlTransaction, Option<String>), ControlError> {
        Ok((transaction, None))
    }
    /// The sensor's name, function, condition and timeout, and the chosen events, newest first; an unknown sensor or event fails the read as invalid.
    type Trial = AssetDocument;
    async fn sensor_trial(
        transaction: ControlTransaction,
        scope: (Uuid, &str),
        (name, choice): (&str, &SensorEventChoice),
        _: Option<&str>,
    ) -> Result<(ControlTransaction, Result<AssetDocument, String>), ControlError> {
        let (transaction, (definition, events)) =
            read_trial(transaction, scope, (name, choice)).await?;
        let trial = json!({
            "sensor": name,
            "function": definition["function"],
            "when": definition["when"],
            "timeout_seconds": definition["timeout_seconds"],
            "events": events,
        });
        Ok((transaction, Ok(AssetDocument(trial))))
    }
    /// Asset locations publish no connection settings.
    type Connection = AssetDocument;
    async fn connections(
        transaction: ControlTransaction,
        _: Vec<Parameter>,
    ) -> Result<(ControlTransaction, BTreeMap<Uuid, AssetDocument>), ControlError> {
        Ok((transaction, BTreeMap::new()))
    }
}

/// Asset projects publish with `dgn publish`; no location agent claims republish work.
impl crate::api::types::RepublishHost for AssetRunHost {
    async fn request_republish(
        _: &dagnet_store::store::models::ControlStore,
        _: (
            &dagnet_auth::credentials::models::AuditContext,
            Option<Uuid>,
        ),
        _: (Uuid, &str),
        _: &crate::platform::models::PersonWorkRequest,
    ) -> Result<bool, ControlError> {
        Err(ControlError::Invalid(
            crate::scheduler::constants::REPUBLISH_UNAVAILABLE.into(),
        ))
    }
    async fn read_republish(
        _: &dagnet_store::store::models::ControlStore,
        _: (
            &dagnet_auth::credentials::models::AuditContext,
            Option<Uuid>,
        ),
        _: (Uuid, &str, Uuid),
        _: u64,
    ) -> Result<Option<crate::platform::models::RepublishStatus>, ControlError> {
        Ok(None)
    }
}

impl crate::api::types::PersonApiHost for AssetRunHost {
    const TARGET_DOCUMENTS: &'static [&'static str] = &[];
}

impl crate::api::types::ProjectReadHost for AssetRunHost {
    type Snapshot = crate::snapshots::models::PublishedSnapshot<AssetDocument>;
    const INVALID_TRIAL_IS_CONFLICT: bool = true;
}

impl crate::api::types::RunPageHost for AssetRunHost {
    type Block = crate::lost_runs::models::LostRunBlock;
    type Blocks = crate::lost_runs::models::LostRunBlocks;
    type Query = crate::api::models::StandaloneRunFollowQuery;
    type Cursor = ();
    type Section = ();
    type Page = crate::scheduler::models::AssetRunFollow;

    fn cursors(query: Self::Query) -> (Self::Query, ()) {
        (query, ())
    }

    async fn section(
        _: &dagnet_store::store::models::ControlStore,
        _: (&dagnet_auth::credentials::models::AuditContext, Uuid),
        _: (Uuid, &str, Uuid),
        _: ((), crate::api::models::DefaultRole),
    ) -> Result<Option<()>, dagnet_api::api::errors::ApiError> {
        Ok(Some(()))
    }

    fn page(
        events: Vec<Self::Event>,
        (): (),
        output: crate::run_output::models::FollowedOutput,
    ) -> Self::Page {
        Self::Page { events, output }
    }
}
