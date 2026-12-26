pub(crate) use crate::fault_types::TransactionFault;
use crate::store_test_types::Backend;

pub(crate) struct CustomRoleTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_removed: [bool; 3],
}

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
pub(crate) struct CredentialTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_hash_length: usize,
}

pub(crate) struct TokenOverlapTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// How long the token has left when it is rotated.
    pub(crate) remaining: chrono::Duration,
    pub(crate) overlap_minutes: i64,
    /// How long after the rotation the old token stops: the overlap, or the token's remaining life if shorter.
    pub(crate) expected_old_token_lasts: chrono::Duration,
}
pub(crate) struct AuditTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_page_length: usize,
}
pub(crate) struct AuditRetentionTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_retained: i64,
}
pub(crate) struct DecisionMatrixTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_matrix: &'static str,
}
pub(crate) struct CliLoginTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_exchanges: usize,
}
pub(crate) struct OidcLoginTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_allowed: usize,
}
pub(crate) struct FindDevelopmentLocationTestCase {
    pub(crate) description: &'static str,
    pub(crate) target: &'static str,
    /// The reader's test of a stored project path.
    pub(crate) same_project: fn(&str) -> bool,
    /// The project whose location is found; none when no location answers.
    pub(crate) expected_project: Option<&'static str>,
}
