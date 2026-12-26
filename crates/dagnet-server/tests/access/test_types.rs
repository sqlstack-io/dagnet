pub(crate) struct CustomRolesTestCase {
    pub description: &'static str,
    pub document: serde_json::Value,
    /// Each published role with its permissions, comma-separated; none when the document is refused.
    pub expected_roles: Option<&'static [(&'static str, &'static str)]>,
    /// Part of the refusal; none when the roles publish.
    pub expected_error: Option<&'static str>,
}
