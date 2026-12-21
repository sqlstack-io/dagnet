use crate::store_test_types::Backend;
pub(crate) struct PeopleTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_role: &'static str,
}

pub(crate) struct PreferenceTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_default: bool,
}

pub(crate) struct ServiceAccountLifecycleTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    /// `dgnk_` and the random characters after it.
    pub(crate) expected_key_length: usize,
    /// Keys that work while a rotation's overlap lasts: the new one and the replaced one.
    pub(crate) expected_overlap_keys: usize,
}

pub(crate) struct ServiceAccountPermissionTestCase {
    pub(crate) description: &'static str,
    /// The built-in role of the person who asks.
    pub(crate) role: dagnet_auth::access::models::BuiltinRole,
    pub(crate) expected_list: reqwest::StatusCode,
    pub(crate) expected_create: reqwest::StatusCode,
}

pub(crate) struct ImportedKeyTestCase {
    pub(crate) description: &'static str,
    pub(crate) key: &'static str,
    /// Part of the refusal.
    pub(crate) expected_error: &'static str,
}

pub(crate) struct ImportedKeyAcceptedTestCase {
    pub(crate) description: &'static str,
    pub(crate) key: &'static str,
    pub(crate) expected_origin: &'static str,
    pub(crate) expected_name: &'static str,
}

pub(crate) struct PersonImportTestCase {
    pub(crate) description: &'static str,
    pub(crate) expected_error: &'static str,
}
pub(crate) struct ServiceAccountRoleTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) from: dagnet_auth::access::models::BuiltinRole,
    pub(crate) to: &'static str,
    pub(crate) expected_roles: &'static [&'static str],
}

pub(crate) struct EncodingTestCase {
    pub(crate) description: &'static str,
    pub(crate) encoding: &'static str,
    pub(crate) bytes: Vec<u8>,
    pub(crate) limit: usize,
    pub(crate) expected_status: reqwest::StatusCode,
    pub(crate) expected_field: Option<&'static str>,
}

pub(crate) struct ClientTestCase {
    pub(crate) description: &'static str,
    pub(crate) path: &'static str,
    pub(crate) expected_status: reqwest::StatusCode,
}
pub(crate) struct KeyedRoleTestCase {
    pub(crate) description: &'static str,
    /// The role of the service account whose key makes the change.
    pub(crate) role: dagnet_auth::access::models::BuiltinRole,
    /// The route, with `{target}`, `{key}`, `{person}` and `{sole_admin}` filled in.
    pub(crate) path: &'static str,
    pub(crate) body: &'static str,
    pub(crate) expected_status: reqwest::StatusCode,
    pub(crate) expected_denials: usize,
}
