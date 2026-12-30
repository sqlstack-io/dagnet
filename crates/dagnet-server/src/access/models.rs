use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Visible targets and installation-wide actions, before the host adds display fields.
#[derive(Debug)]
pub struct PersonGrants<A> {
    pub name: String,
    pub actions: Vec<A>,
    pub locations: Vec<TargetGrants<A>>,
}

/// The publication identifies which host metadata belongs to this target.
#[derive(Debug)]
pub struct TargetGrants<A> {
    pub snapshot_id: Uuid,
    pub location_id: Uuid,
    pub name: String,
    pub target: String,
    pub actions: Vec<A>,
}

/// What a target's role overview is built from, read in one transaction.
#[derive(Debug)]
pub(crate) struct RoleFacts {
    pub(crate) custom: Vec<dagnet_store::store::types::Row>,
    pub(crate) holders: std::collections::BTreeMap<String, u64>,
    pub(crate) descriptions: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct RoleHolderCount {
    pub(crate) role_key: String,
    pub(crate) holders: u64,
}

#[derive(Debug, serde::Deserialize)]
pub struct CurrentSnapshotId {
    pub snapshot_id: Uuid,
}

/// A role usable on one location target: built in, or published by the location's project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RoleOverview<G> {
    pub key: String,
    pub builtin: bool,
    /// The project's description; absent for built-in roles.
    pub description: Option<String>,
    /// Built-in roles: one grant without selectors, meaning every node. Custom roles: their published grants.
    pub grants: Vec<G>,
    /// Active people holding the role here or everywhere, assigned directly or through an SSO group.
    pub holders: u64,
}

/// Node selectors, the actions they grant, and the nodes each selector matched when published.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RoleOverviewGrant<A> {
    pub nodes: Vec<String>,
    pub permissions: Vec<A>,
    pub matched: std::collections::BTreeMap<String, Vec<String>>,
}
/// A row whose location and target decide whether a person's target-scoped read may name it.
#[derive(Clone, Copy, Debug)]
pub enum TargetRow {
    Run(Uuid),
    Trigger(Uuid),
}
use dagnet_auth::access::models::BuiltinRole;
use dagnet_auth::access::types::AccessAction;
/// Closed permission vocabulary; unknown actions fail deserialization.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
pub enum Action {
    #[serde(rename = "view")]
    View,
    #[serde(rename = "view.evidence")]
    ViewEvidence,
    #[serde(rename = "job.run")]
    JobRun,
    #[serde(rename = "run.cancel")]
    RunCancel,
    #[serde(rename = "run.rerun")]
    RunRerun,
    #[serde(rename = "run.rewrite_history")]
    RunRewriteHistory,
    #[serde(rename = "run.prioritise")]
    RunPrioritise,
    #[serde(rename = "run.vars")]
    RunVars,
    #[serde(rename = "run.janitor")]
    RunJanitor,
    #[serde(rename = "trigger.toggle")]
    TriggerToggle,
    #[serde(rename = "sensor.reset_cursor")]
    SensorResetCursor,
    #[serde(rename = "run.adhoc")]
    RunAdhoc,
    #[serde(rename = "location.republish")]
    LocationRepublish,
    #[serde(rename = "snapshot.publish")]
    SnapshotPublish,
    #[serde(rename = "sandbox_worker.connect")]
    SandboxWorkerConnect,
    #[serde(rename = "user.manage")]
    UserManage,
    #[serde(rename = "role.assign")]
    RoleAssign,
    #[serde(rename = "audit.view")]
    AuditView,
}

impl AccessAction for Action {
    fn actions() -> &'static [Self] {
        &[
            Action::View,
            Action::ViewEvidence,
            Action::JobRun,
            Action::RunCancel,
            Action::RunRerun,
            Action::RunRewriteHistory,
            Action::RunPrioritise,
            Action::RunVars,
            Action::RunJanitor,
            Action::TriggerToggle,
            Action::SensorResetCursor,
            Action::RunAdhoc,
            Action::LocationRepublish,
            Action::SnapshotPublish,
            Action::SandboxWorkerConnect,
            Action::UserManage,
            Action::RoleAssign,
            Action::AuditView,
        ]
    }

    fn builtin_allows(role: BuiltinRole, action: Self) -> bool {
        use Action::{
            JobRun, LocationRepublish, RunAdhoc, RunCancel, RunRerun, TriggerToggle, View,
        };
        match role {
            BuiltinRole::Admin => true,
            BuiltinRole::Viewer => action == View,
            BuiltinRole::Operator | BuiltinRole::Developer => {
                matches!(
                    action,
                    View | JobRun | RunCancel | RunRerun | TriggerToggle | LocationRepublish
                ) || role == BuiltinRole::Developer && action == RunAdhoc
            }
        }
    }

    const VIEW: Self = Action::View;
    const USER_MANAGE: Self = Action::UserManage;
    const ROLE_ASSIGN: Self = Action::RoleAssign;
}

impl dagnet_auth::access::types::AmbientGrant<Action> for crate::api::models::DefaultRole {
    fn ambient_grant(&self, action: Action) -> Option<String> {
        (*self == Self::Viewer && Action::builtin_allows(BuiltinRole::Viewer, action))
            .then(|| "default:viewer".into())
    }
}

impl crate::run_output::types::OutputAccess for Action {
    fn view_evidence() -> Self {
        Self::ViewEvidence
    }
}

impl crate::access::types::RoleDescriptions for Action {
    async fn descriptions(
        transaction: dagnet_store::store::models::ControlTransaction,
        snapshot_id: Uuid,
    ) -> Result<
        (
            dagnet_store::store::models::ControlTransaction,
            std::collections::BTreeMap<String, String>,
        ),
        dagnet_store::store::errors::ControlError,
    > {
        let (transaction, mut documents) =
            crate::snapshots::main::read_snapshot_documents::read_snapshot_documents(
                transaction,
                snapshot_id,
                Some(&[crate::scheduler::constants::MANIFEST_DOCUMENT]),
            )
            .await?;
        let manifest = documents
            .remove(crate::scheduler::constants::MANIFEST_DOCUMENT)
            .unwrap_or_default();
        Ok((
            transaction,
            crate::access::main::decode_role_descriptions::decode_role_descriptions::<Action>(
                manifest.get("roles"),
            )?,
        ))
    }
}

impl crate::api::types::PersonAction for Action {}

impl crate::sensors::types::SensorReadAccess for Action {
    const VIEW_EVIDENCE: Self = Action::ViewEvidence;
    const TRIGGER_TOGGLE: Self = Action::TriggerToggle;
    const SENSOR_RESET_CURSOR: Self = Action::SensorResetCursor;
}

impl crate::access::types::AuditAccess for Action {
    fn audit_view() -> Self {
        Self::AuditView
    }
}

/// The standalone server passes stored platform events through as written, so it reads their location states and run failures as plain JSON.
impl crate::acknowledgements::types::AcknowledgementHost for Action {
    fn run_changed(run_id: uuid::Uuid) -> dagnet_store::store::models::ChangeKey {
        crate::changes::models::Change::Run(run_id).into()
    }
    fn attention_changed(
        location_id: uuid::Uuid,
        target: &str,
    ) -> dagnet_store::store::models::ChangeKey {
        crate::changes::models::Change::Attention(location_id, target.into()).into()
    }
    type LocationState = serde_json::Value;
    type RunFailure = serde_json::Value;
}

/// The standalone server reads triggers but cannot change them yet; every change is refused before it is authorized or recorded.
impl crate::scheduler::types::TriggerOperator for Action {
    async fn authorize(
        _transaction: dagnet_store::store::models::ControlTransaction,
        _who: (&dagnet_auth::credentials::models::AuditContext, uuid::Uuid),
        _request: &crate::scheduler::models::TriggerChangeRequest,
    ) -> Result<
        (
            dagnet_store::store::models::ControlTransaction,
            (
                dagnet_auth::credentials::models::AuditContext,
                crate::scheduler::models::TriggerChangeRequest,
            ),
        ),
        dagnet_store::store::errors::ControlError,
    > {
        Err(dagnet_store::store::errors::ControlError::Invalid(
            crate::access::constants::TRIGGER_CHANGES_UNAVAILABLE.into(),
        ))
    }
    async fn choice_needed(
        transaction: dagnet_store::store::models::ControlTransaction,
        _request: &crate::scheduler::models::TriggerChangeRequest,
    ) -> Result<
        (
            dagnet_store::store::models::ControlTransaction,
            Option<crate::scheduler::models::SensorChoiceNeeded>,
        ),
        dagnet_store::store::errors::ControlError,
    > {
        Ok((transaction, None))
    }
    async fn apply(
        _transaction: dagnet_store::store::models::ControlTransaction,
        _context: &dagnet_auth::credentials::models::AuditContext,
        _request: &crate::scheduler::models::TriggerChangeRequest,
    ) -> Result<
        (dagnet_store::store::models::ControlTransaction, bool),
        dagnet_store::store::errors::ControlError,
    > {
        Err(dagnet_store::store::errors::ControlError::Invalid(
            crate::access::constants::TRIGGER_CHANGES_UNAVAILABLE.into(),
        ))
    }
}

/// What a person may do, for display only: every request still checks its own authorization.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct PersonAccess {
    pub principal_id: Uuid,
    pub name: String,
    /// The actions the person holds outside any one location.
    pub actions: Vec<Action>,
    /// The current targets the person may view, ordered by location name, then target.
    pub locations: Vec<LocationAccess>,
}

/// One current target a person may view, with the actions they hold on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct LocationAccess {
    pub location_id: Uuid,
    pub name: String,
    pub target: String,
    pub actions: Vec<Action>,
}

/// One project role of a published `roles` document: what it is for, and its grants of node selectors.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(bound(deserialize = "A: Deserialize<'de> + Ord"))]
pub struct RoleDefinition<A> {
    pub description: String,
    pub grants: Vec<dagnet_auth::access::models::RoleGrant<A>>,
}
