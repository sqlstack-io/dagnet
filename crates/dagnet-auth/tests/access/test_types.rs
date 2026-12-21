use crate::store_test_types::Backend;
use dagnet_auth::access::{models::BuiltinRole, types::AccessAction};

pub(crate) struct AdministratorTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_administrators: usize,
}

pub(crate) struct AdministratorRecoveryTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_recoveries: usize,
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Action {
    View,
    #[serde(rename = "user.manage")]
    UserManage,
    #[serde(rename = "role.assign")]
    RoleAssign,
}

impl AccessAction for Action {
    fn actions() -> &'static [Self] {
        &[Self::View, Self::UserManage, Self::RoleAssign]
    }
    fn builtin_allows(role: BuiltinRole, action: Self) -> bool {
        matches!(role, BuiltinRole::Admin) || action == Self::View
    }
    const VIEW: Self = Self::View;
    const USER_MANAGE: Self = Self::UserManage;
    const ROLE_ASSIGN: Self = Self::RoleAssign;
}
