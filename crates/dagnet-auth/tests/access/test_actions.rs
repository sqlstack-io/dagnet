//! A fixture host with the same action vocabulary as the recorded decision matrices.
use dagnet_auth::access::{models::BuiltinRole, types::AccessAction};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum Action {
    #[serde(rename = "view")]
    View,
    #[serde(rename = "view.sql")]
    ViewSql,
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
    #[serde(rename = "run.warehouse")]
    RunWarehouse,
    #[serde(rename = "run.vars")]
    RunVars,
    #[serde(rename = "run.load")]
    RunLoad,
    #[serde(rename = "run.clone")]
    RunClone,
    #[serde(rename = "run.janitor")]
    RunJanitor,
    #[serde(rename = "trigger.toggle")]
    TriggerToggle,
    #[serde(rename = "sensor.reset_cursor")]
    SensorResetCursor,
    #[serde(rename = "run.adhoc")]
    RunAdhoc,
    #[serde(rename = "connection.test")]
    ConnectionTest,
    #[serde(rename = "location.republish")]
    LocationRepublish,
    /// Run a model's query read-only and read its first rows, which spends warehouse time.
    #[serde(rename = "data.preview")]
    DataPreview,
    #[serde(rename = "user.manage")]
    UserManage,
    #[serde(rename = "role.assign")]
    RoleAssign,
    #[serde(rename = "audit.view")]
    AuditView,
}
pub(crate) const ACTIONS: [Action; 22] = [
    Action::View,
    Action::ViewSql,
    Action::ViewEvidence,
    Action::JobRun,
    Action::RunCancel,
    Action::RunRerun,
    Action::RunRewriteHistory,
    Action::RunPrioritise,
    Action::RunWarehouse,
    Action::RunVars,
    Action::RunLoad,
    Action::RunClone,
    Action::RunJanitor,
    Action::TriggerToggle,
    Action::SensorResetCursor,
    Action::RunAdhoc,
    Action::ConnectionTest,
    Action::LocationRepublish,
    Action::DataPreview,
    Action::UserManage,
    Action::RoleAssign,
    Action::AuditView,
];

impl AccessAction for Action {
    fn actions() -> &'static [Self] {
        &ACTIONS
    }
    fn builtin_allows(role: BuiltinRole, action: Self) -> bool {
        use Action::{
            ConnectionTest, DataPreview, JobRun, LocationRepublish, RunAdhoc, RunCancel, RunRerun,
            TriggerToggle, View, ViewSql,
        };
        role == BuiltinRole::Admin
            || action == View
            || (role != BuiltinRole::Viewer
                && matches!(
                    action,
                    JobRun | RunCancel | RunRerun | TriggerToggle | LocationRepublish
                ))
            || (role == BuiltinRole::Developer
                && matches!(action, ViewSql | RunAdhoc | ConnectionTest | DataPreview))
    }
    const VIEW: Self = Self::View;
    const USER_MANAGE: Self = Self::UserManage;
    const ROLE_ASSIGN: Self = Self::RoleAssign;
}
