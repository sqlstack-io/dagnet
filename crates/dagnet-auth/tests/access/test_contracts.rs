//! Credential contracts compiled within the credential owner.

#[path = "test_actions.rs"]
pub(crate) mod actions;
#[path = "helpers.rs"]
pub(crate) mod helpers;

#[path = "test_administrators.rs"]
mod test_administrators;

#[path = "passwords/test_contract.rs"]
mod test_passwords;

#[path = "claims/helpers.rs"]
mod claims;
#[path = "matrix/extended/helpers.rs"]
mod matrix_extended;
#[path = "matrix/helpers.rs"]
mod matrix_helpers;
#[path = "matrix/test_types.rs"]
mod matrix_types;
#[path = "matrix/roles/helpers.rs"]
mod role_helpers;
#[path = "test_audit.rs"]
mod test_audit;
#[path = "test_audit_retention.rs"]
mod test_audit_retention;
#[path = "test_cli_login.rs"]
mod test_cli_login;
#[path = "test_custom_roles.rs"]
mod test_custom_roles;
#[path = "test_decision_matrix.rs"]
mod test_decision_matrix;
#[path = "test_find_development_location.rs"]
mod test_find_development_location;
#[path = "test_recovery.rs"]
mod test_recovery;
#[path = "sessions/test_contract.rs"]
mod test_sessions;
#[path = "test_tokens.rs"]
mod test_tokens;
#[path = "test_types.rs"]
pub(crate) mod test_types;
