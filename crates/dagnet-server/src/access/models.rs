use serde::{Deserialize, Serialize};
use uuid::Uuid;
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RoleDefinition {
    pub description: String,
    pub grants: Vec<crate::access::types::RoleGrant>,
}
