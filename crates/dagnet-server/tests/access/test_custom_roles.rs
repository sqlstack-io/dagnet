//! A host's own action vocabulary goes through DagNet's role rules, and its administrative actions stay out of roles.
use crate::access::test_types::CustomRolesTestCase;
use crate::actions::Action;
use dagnet_server::access::main::decode_role_descriptions::decode_role_descriptions;
use dagnet_server::access::main::decode_roles::decode_roles;
use dagnet_server::access::types::AuditAccess;
use serde_json::json;

impl AuditAccess for Action {
    fn audit_view() -> Self {
        Self::AuditView
    }
}

#[test]
fn given_a_hosts_roles_document_when_decoded_then_only_non_administrative_grants_publish() {
    let test_cases = [
        CustomRolesTestCase {
            description: "a role of the host's own actions, granted twice",
            document: json!({"analyst": {"description": "Reads SQL", "grants": [
                {"nodes": ["tag:finance"], "permissions": ["view.sql", "data.preview"]},
                {"nodes": ["tag:finance"], "permissions": ["data.preview", "view.sql"]}
            ]}}),
            expected_roles: Some(&[("analyst", "view.sql,data.preview")]),
            expected_error: None,
        },
        CustomRolesTestCase {
            description: "the host's audit action",
            document: json!({"history_reader": {"description": "Reads history", "grants": [
                {"nodes": ["tag:finance"], "permissions": ["view", "audit.view"]}
            ]}}),
            expected_roles: None,
            expected_error: Some("role history_reader needs a description"),
        },
        CustomRolesTestCase {
            description: "role assignment",
            document: json!({"lead": {"description": "Hands out roles", "grants": [
                {"nodes": ["*"], "permissions": ["role.assign"]}
            ]}}),
            expected_roles: None,
            expected_error: Some("role lead needs a description"),
        },
        CustomRolesTestCase {
            description: "a built-in role's key, in another case",
            document: json!({"Viewer": {"description": "Reads", "grants": [
                {"nodes": ["*"], "permissions": ["view"]}
            ]}}),
            expected_roles: None,
            expected_error: Some("role Viewer needs a description"),
        },
        CustomRolesTestCase {
            description: "an action outside the host's vocabulary",
            document: json!({"builder": {"description": "Builds", "grants": [
                {"nodes": ["*"], "permissions": ["asset.materialize"]}
            ]}}),
            expected_roles: None,
            expected_error: Some("roles: unknown variant `asset.materialize`"),
        },
    ];
    for test_case in test_cases {
        let decoded = decode_roles::<Action>(Some(&test_case.document));
        let roles: Option<Vec<(String, String)>> = decoded.as_ref().ok().map(|roles| {
            roles
                .iter()
                .map(|(key, grants)| {
                    let permissions: Vec<String> = grants
                        .iter()
                        .flat_map(|grant| &grant.permissions)
                        .map(|action| json!(action).as_str().unwrap_or_default().to_owned())
                        .collect();
                    (key.clone(), permissions.join(","))
                })
                .collect()
        });
        let error = decoded.as_ref().err().map(ToString::to_string);
        assert_eq!(
            roles,
            test_case.expected_roles.map(|roles| roles
                .iter()
                .map(|(key, permissions)| ((*key).to_owned(), (*permissions).to_owned()))
                .collect()),
            "{}",
            test_case.description
        );
        assert_eq!(
            error.as_deref().map(|error| test_case
                .expected_error
                .is_some_and(|expected| error.contains(expected))),
            test_case.expected_error.map(|_| true),
            "{}: {error:?}",
            test_case.description
        );
    }
    assert_eq!(
        decode_role_descriptions::<Action>(Some(&json!({"analyst": {
            "description": "Reads SQL",
            "grants": [{"nodes": ["*"], "permissions": ["view.sql"]}]
        }})))
        .expect("descriptions"),
        [("analyst".to_owned(), "Reads SQL".to_owned())].into()
    );
}
