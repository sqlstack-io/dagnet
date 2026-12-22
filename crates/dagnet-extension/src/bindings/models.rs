//! Built-in roles for the standalone control store.
use dagnet_auth::access::models::BuiltinRole;
use dagnet_auth::access::types::AccessAction;
use serde::{Deserialize, Serialize};
/// Closed permission vocabulary; unknown actions fail deserialization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum Action {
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

/// Local credential commands cannot return a warehouse work record.
#[derive(Debug, Serialize)]
pub(crate) enum NoWorkRecord {}
