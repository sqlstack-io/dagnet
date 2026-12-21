//! Service accounts at the access router boundary, after host authentication.
use crate::actions::Action;
use crate::helpers::{
    SERVICE_KEY_PREFIX, authenticate, end_overlaps, get, owner, post, rows, service_account,
};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use crate::test_types::{
    ImportedKeyAcceptedTestCase, ImportedKeyTestCase, KeyedRoleTestCase, PersonImportTestCase,
    ServiceAccountLifecycleTestCase, ServiceAccountPermissionTestCase, ServiceAccountRoleTestCase,
};
use dagnet_auth::access::main::administrators::assign_builtin_role::assign_builtin_role;
use dagnet_auth::access::main::administrators::grant_admin::grant_admin;
use dagnet_auth::access::main::people::bootstrap_user::bootstrap_user;
use dagnet_auth::access::main::service_accounts::create_service_account::create_service_account;
use dagnet_auth::access::models::BuiltinRole;
use dagnet_auth::access::models::{NewServiceAccount, ServiceAccountAuthority};
use dagnet_auth::access::models::{RoleAssignmentRequest, RoleKey};
use dagnet_auth::credentials::main::identities::create_principal::create_principal;
use dagnet_auth::credentials::main::service_keys::authenticate_service_key::authenticate_service_key;
use dagnet_auth::credentials::models::ServiceKeyCheck;
use dagnet_core::digest::main::sha256_hex::sha256_hex;
use reqwest::StatusCode;
use serde_json::{Value, json};

#[test]
fn given_a_service_account_when_its_key_is_used_rotated_and_disabled_then_only_working_keys_authenticate()
 {
    let test_cases = [
        ServiceAccountLifecycleTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_key_length: 45,
            expected_overlap_keys: 2,
        },
        ServiceAccountLifecycleTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_key_length: 45,
            expected_overlap_keys: 2,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let ada = bootstrap_user(store, &owner(), "ada").await.expect("admin");
            let replica = crate::store_helpers::open_store(&fixture.address)
                .await
                .expect("second connection");

            let (status, issued) = post(store,ada,"/api/admin/service-accounts",
                &json!({"name": "orders-deploy", "description": "Release pipeline", "role": "developer"}),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "{}: create {issued}",
                test_case.description
            );
            let key = issued["key"].as_str().expect("key").to_owned();
            let id = issued["account"]["principal_id"]
                .as_str()
                .expect("id")
                .to_owned();
            assert_eq!(
                (key.starts_with("dgnk_"), key.len()),
                (true, test_case.expected_key_length),
                "{}: key shape",
                test_case.description
            );
            assert_eq!(
                (
                    &issued["account"]["keys"][0]["prefix"],
                    &issued["account"]["role"]
                ),
                (&json!(key[..11]), &json!("developer")),
                "{}: prefix and role",
                test_case.description
            );
            let (_, listed) = get(store, ada, "/api/admin/service-accounts").await;
            assert!(
                listed.to_string().contains("orders-deploy") && !listed.to_string().contains(&key),
                "{}: listed without its key",
                test_case.description
            );
            let stored = rows(store, "dgn_service_account_keys").await;
            assert_eq!(
                stored[0]["secret_hash"],
                json!(sha256_hex(key.as_bytes())),
                "{}: only the hash is stored",
                test_case.description
            );
            for table in [
                "dgn_service_account_keys",
                "dgn_service_accounts",
                "dgn_principals",
                "dgn_security_audit",
            ] {
                let text = serde_json::to_string(&rows(store, table).await).expect("rows");
                assert!(
                    !text.contains(&key[5..]),
                    "{}: {table} keeps no key",
                    test_case.description
                );
            }
            let (_, people) = get(store, ada, "/api/admin/people").await;
            assert!(
                !people.to_string().contains("orders-deploy"),
                "{}: not listed as a person",
                test_case.description
            );

            assert_eq!(
                authenticate(&replica, &key).await,
                Ok("orders-deploy".to_owned()),
                "{}: identity for a valid key",
                test_case.description
            );

            let ops = service_account(store, "ops-bot", BuiltinRole::Admin).await;
            assert_eq!(
                post(
                    store,
                    ops.account.principal_id,
                    "/api/admin/service-accounts",
                    &json!({"name":"report-export","role":"viewer"})
                )
                .await
                .0,
                StatusCode::OK
            );
            assert_eq!(
                get(
                    store,
                    uuid::Uuid::parse_str(&id).expect("id"),
                    "/api/admin/service-accounts"
                )
                .await
                .0,
                StatusCode::FORBIDDEN
            );
            let keys = format!("/api/admin/service-accounts/{id}/keys");
            let (status, rotated) = post(store, ada, &keys, &json!({"overlap_minutes": 60})).await;
            let second = rotated["key"].as_str().expect("new key").to_owned();
            assert_eq!(
                (status, rotated["account"]["keys"].as_array().map(Vec::len)),
                (StatusCode::OK, Some(test_case.expected_overlap_keys)),
                "{}: rotation with an overlap",
                test_case.description
            );
            assert_eq!(
                (
                    authenticate(&replica, &key).await,
                    authenticate(&replica, &second).await
                ),
                (Ok("orders-deploy".into()), Ok("orders-deploy".into())),
                "{}: both keys work during the overlap",
                test_case.description
            );
            end_overlaps(store, uuid::Uuid::parse_str(&id).expect("uuid")).await;
            assert_eq!(
                (
                    authenticate(&replica, &key).await,
                    authenticate(&replica, &second).await
                ),
                (
                    Err("the key's rotation overlap ended"),
                    Ok("orders-deploy".into())
                ),
                "{}: the old key stops when the overlap ends",
                test_case.description
            );

            assert!(
                rows(store, "dgn_security_audit")
                    .await
                    .iter()
                    .any(|row| row["action"] == "service_account.key_refused"
                        && row["actor"] == format!("principal:{id}"))
            );
            let (_, rotated) = post(store, ada, &keys, &json!({"overlap_minutes": null})).await;
            let third = rotated["key"].as_str().expect("third key").to_owned();
            let disabled = format!("/api/admin/service-accounts/{id}/disabled");
            let after_rotation = authenticate(&replica, &second).await;
            post(store, ada, &disabled, &json!({"disabled": true})).await;
            let while_disabled = authenticate(&replica, &third).await;
            post(store, ada, &disabled, &json!({"disabled": false})).await;
            let once_enabled = authenticate(&replica, &third).await;
            assert_eq!(
                (after_rotation, while_disabled, once_enabled),
                (
                    Err("the key was stopped"),
                    Err("the service account is disabled"),
                    Ok("orders-deploy".into())
                ),
                "{}: no overlap stops the old key; disabling stops every key until enabled",
                test_case.description
            );

            let (_, listed) = get(store, ada, "/api/admin/service-accounts").await;
            let account = listed
                .as_array()
                .into_iter()
                .flatten()
                .find(|a| a["name"] == json!("orders-deploy"))
                .cloned()
                .unwrap_or(Value::Null);
            let key_id = account["keys"][0]["key_id"].as_str().expect("key id");
            let revoke = format!("/api/admin/service-accounts/{id}/keys/{key_id}/revoke");
            let (status, after) = post(store, ada, &revoke, &Value::Null).await;
            assert_eq!(
                (
                    account["last_used_at"].is_string(),
                    status,
                    after["keys"].as_array().map(Vec::len),
                    authenticate(&replica, &third).await
                ),
                (true, StatusCode::OK, Some(0), Err("the key was stopped")),
                "{}: last use recorded, and a key can be stopped outright",
                test_case.description
            );

            crate::store_helpers::close_store(replica).await;
            close_test_store(fixture).await;
        });
    }
}
#[test]
fn given_people_with_built_in_roles_when_they_manage_service_accounts_then_only_administrators_can()
{
    let test_cases = [
        ServiceAccountPermissionTestCase {
            description: "an administrator lists and adds",
            role: BuiltinRole::Admin,
            expected_list: StatusCode::OK,
            expected_create: StatusCode::OK,
        },
        ServiceAccountPermissionTestCase {
            description: "a developer is refused both",
            role: BuiltinRole::Developer,
            expected_list: StatusCode::FORBIDDEN,
            expected_create: StatusCode::FORBIDDEN,
        },
        ServiceAccountPermissionTestCase {
            description: "a viewer is refused both",
            role: BuiltinRole::Viewer,
            expected_list: StatusCode::FORBIDDEN,
            expected_create: StatusCode::FORBIDDEN,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Sqlite).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let ada = create_principal(store, &owner(), "ada")
                .await
                .expect("person");
            grant_admin(store, &owner(), ada)
                .await
                .expect("administrator");
            let person = create_principal(store, &owner(), "sam")
                .await
                .expect("person");
            let role = RoleAssignmentRequest {
                principal_id: person,
                role: RoleKey::Builtin(test_case.role),
                location_id: None,
                target: None,
                revoke: false,
            };
            assign_builtin_role::<Action>(store, (&owner(), ada), &role)
                .await
                .expect("role");

            let (list, _) = get(store, person, "/api/admin/service-accounts").await;
            let (create, _) = post(
                store,
                person,
                "/api/admin/service-accounts",
                &json!({"name": "orders-export", "role": "operator"}),
            )
            .await;
            assert_eq!(
                (list, create),
                (test_case.expected_list, test_case.expected_create),
                "{}",
                test_case.description
            );

            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_chosen_key_that_breaks_the_import_rules_when_the_owner_imports_it_then_it_is_refused() {
    let test_cases = [
        ImportedKeyTestCase {
            description: "a key of 31 characters after the prefix is refused",
            key: "dgnk_0123456789abcdefghijABCDEFGHIJK",
            expected_error: "at least 32 characters",
        },
        ImportedKeyTestCase {
            description: "a key without the prefix is refused",
            key: "0123456789abcdefghijABCDEFGHIJKLMNOPQRSTUV",
            expected_error: "must start with dgnk_",
        },
        ImportedKeyTestCase {
            description: "a key with a space is refused",
            key: "dgnk_0123456789abcdefghij ABCDEFGHIJKLMNOP",
            expected_error: "without spaces",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Sqlite).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let request = NewServiceAccount {
                name: "orders-deploy".into(),
                description: None,
                role: BuiltinRole::Viewer,
            };
            let refused = create_service_account::<Action>(
                store,
                (&owner(), ServiceAccountAuthority::Owner),
                (&request, Some(test_case.key)),
                SERVICE_KEY_PREFIX,
            )
            .await
            .map(|issued| issued.account.name);
            let error = refused.map_err(|error| error.to_string());
            assert_eq!(
                (
                    error
                        .as_ref()
                        .err()
                        .is_some_and(|text| text.contains(test_case.expected_error)),
                    rows(store, "dgn_service_accounts").await.len()
                ),
                (true, 0),
                "{}: {error:?}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_chosen_key_of_at_least_32_characters_when_the_owner_imports_it_then_it_works() {
    let test_cases = [ImportedKeyAcceptedTestCase {
        description: "a key of 32 characters after the prefix",
        key: "dgnk_0123456789abcdefghijABCDEFGHIJKL",
        expected_origin: "imported",
        expected_name: "orders-deploy",
    }];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Sqlite).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let request = NewServiceAccount {
                name: "orders-deploy".into(),
                description: None,
                role: BuiltinRole::Viewer,
            };
            let issued = create_service_account::<Action>(
                store,
                (&owner(), ServiceAccountAuthority::Owner),
                (&request, Some(test_case.key)),
                SERVICE_KEY_PREFIX,
            )
            .await
            .expect("imported");

            assert_eq!(
                (
                    issued.key.0.as_str(),
                    serde_json::to_value(issued.account.keys[0].origin).expect("origin"),
                    authenticate(store, test_case.key).await
                ),
                (
                    test_case.key,
                    json!(test_case.expected_origin),
                    Ok(test_case.expected_name.into())
                ),
                "{}",
                test_case.description
            );

            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_person_when_they_offer_a_chosen_key_then_only_the_cli_may_import_one() {
    let test_cases = [PersonImportTestCase {
        description: "a person's request with a chosen key",
        expected_error: "only be imported with the CLI",
    }];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Sqlite).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let person = create_principal(store, &owner(), "ada")
                .await
                .expect("person");
            let request = NewServiceAccount {
                name: "orders-export".into(),
                description: None,
                role: BuiltinRole::Viewer,
            };
            let refused = create_service_account::<Action>(
                store,
                (&owner(), ServiceAccountAuthority::Person(person)),
                (&request, Some("dgnk_0123456789abcdefghijABCDEFGHIJKLMNOP")),
                SERVICE_KEY_PREFIX,
            )
            .await;
            assert!(
                refused.is_err_and(|error| error.to_string().contains(test_case.expected_error)),
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_service_account_role_change_when_it_applies_then_the_new_role_replaces_the_old_in_one_change()
 {
    let test_cases = [
        ServiceAccountRoleTestCase {
            description: "admin to viewer on SQLite",
            backend: Backend::Sqlite,
            from: BuiltinRole::Admin,
            to: "viewer",
            expected_roles: &["viewer"],
        },
        ServiceAccountRoleTestCase {
            description: "admin to viewer on PostgreSQL",
            backend: Backend::Postgres,
            from: BuiltinRole::Admin,
            to: "viewer",
            expected_roles: &["viewer"],
        },
        ServiceAccountRoleTestCase {
            description: "viewer to admin on PostgreSQL",
            backend: Backend::Postgres,
            from: BuiltinRole::Viewer,
            to: "admin",
            expected_roles: &["admin"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let ada = bootstrap_user(store, &owner(), "ada").await.expect("admin");
            let deploy = service_account(store, "orders-deploy", test_case.from).await;

            let path = format!(
                "/api/admin/service-accounts/{}/role",
                deploy.account.principal_id
            );
            let (status, account) = post(store, ada, &path, &json!({"role": test_case.to})).await;
            let mut held: Vec<String> = rows(store, "dgn_role_assignments")
                .await
                .into_iter()
                .filter(|row| row["principal_id"] == json!(deploy.account.principal_id.to_string()))
                .filter_map(|row| row["role_key"].as_str().map(str::to_owned))
                .collect();
            held.sort();
            assert_eq!(
                (status, account["role"].clone(), held),
                (
                    StatusCode::OK,
                    json!(test_case.to),
                    test_case
                        .expected_roles
                        .iter()
                        .map(|r| (*r).to_owned())
                        .collect::<Vec<_>>()
                ),
                "{}",
                test_case.description
            );

            close_test_store(fixture).await;
        });
    }
}
#[test]
fn given_a_service_account_when_its_key_manages_accounts_or_roles_then_its_role_decides_as_for_a_person()
 {
    let test_cases = [
        KeyedRoleTestCase {
            description: "an admin key may add a service account",
            role: BuiltinRole::Admin,
            path: "/api/admin/service-accounts",
            body: r#"{"name": "report-export", "role": "admin"}"#,
            expected_status: StatusCode::OK,
            expected_denials: 0,
        },
        KeyedRoleTestCase {
            description: "an admin key may rotate a service account's key",
            role: BuiltinRole::Admin,
            path: "/api/admin/service-accounts/{target}/keys",
            body: r#"{"overlap_minutes": 60}"#,
            expected_status: StatusCode::OK,
            expected_denials: 0,
        },
        KeyedRoleTestCase {
            description: "an admin key may stop a service account's key",
            role: BuiltinRole::Admin,
            path: "/api/admin/service-accounts/{target}/keys/{key}/revoke",
            body: r#"null"#,
            expected_status: StatusCode::OK,
            expected_denials: 0,
        },
        KeyedRoleTestCase {
            description: "an admin key may disable a service account",
            role: BuiltinRole::Admin,
            path: "/api/admin/service-accounts/{target}/disabled",
            body: r#"{"disabled": true}"#,
            expected_status: StatusCode::OK,
            expected_denials: 0,
        },
        KeyedRoleTestCase {
            description: "an admin key may change a service account's role",
            role: BuiltinRole::Admin,
            path: "/api/admin/service-accounts/{target}/role",
            body: r#"{"role": "admin"}"#,
            expected_status: StatusCode::OK,
            expected_denials: 0,
        },
        KeyedRoleTestCase {
            description: "an admin key may give a person a role",
            role: BuiltinRole::Admin,
            path: "/api/admin/roles",
            body: r#"{"principal_id": "{person}", "role": "developer", "location_id": null, "target": null, "revoke": false}"#,
            expected_status: StatusCode::OK,
            expected_denials: 0,
        },
        KeyedRoleTestCase {
            description: "an admin key may make a person an admin",
            role: BuiltinRole::Admin,
            path: "/api/admin/people/{person}",
            body: r#""grant""#,
            expected_status: StatusCode::OK,
            expected_denials: 0,
        },
        KeyedRoleTestCase {
            description: "a developer key may not add a service account",
            role: BuiltinRole::Developer,
            path: "/api/admin/service-accounts",
            body: r#"{"name": "report-export", "role": "admin"}"#,
            expected_status: StatusCode::FORBIDDEN,
            expected_denials: 1,
        },
        KeyedRoleTestCase {
            description: "a developer key may not rotate a service account's key",
            role: BuiltinRole::Developer,
            path: "/api/admin/service-accounts/{target}/keys",
            body: r#"{"overlap_minutes": 60}"#,
            expected_status: StatusCode::FORBIDDEN,
            expected_denials: 1,
        },
        KeyedRoleTestCase {
            description: "a developer key may not stop a service account's key",
            role: BuiltinRole::Developer,
            path: "/api/admin/service-accounts/{target}/keys/{key}/revoke",
            body: r#"null"#,
            expected_status: StatusCode::FORBIDDEN,
            expected_denials: 1,
        },
        KeyedRoleTestCase {
            description: "a developer key may not disable a service account",
            role: BuiltinRole::Developer,
            path: "/api/admin/service-accounts/{target}/disabled",
            body: r#"{"disabled": true}"#,
            expected_status: StatusCode::FORBIDDEN,
            expected_denials: 1,
        },
        KeyedRoleTestCase {
            description: "a developer key may not change a service account's role",
            role: BuiltinRole::Developer,
            path: "/api/admin/service-accounts/{target}/role",
            body: r#"{"role": "admin"}"#,
            expected_status: StatusCode::FORBIDDEN,
            expected_denials: 1,
        },
        KeyedRoleTestCase {
            description: "a developer key may not give a person a role",
            role: BuiltinRole::Developer,
            path: "/api/admin/roles",
            body: r#"{"principal_id": "{person}", "role": "developer", "location_id": null, "target": null, "revoke": false}"#,
            expected_status: StatusCode::FORBIDDEN,
            expected_denials: 1,
        },
        KeyedRoleTestCase {
            description: "a developer key may not make a person an admin",
            role: BuiltinRole::Developer,
            path: "/api/admin/people/{person}",
            body: r#""grant""#,
            expected_status: StatusCode::FORBIDDEN,
            expected_denials: 1,
        },
        KeyedRoleTestCase {
            description: "an admin key may not revoke the last person admin",
            role: BuiltinRole::Admin,
            path: "/api/admin/people/{sole_admin}",
            body: r#""revoke""#,
            expected_status: StatusCode::FORBIDDEN,
            expected_denials: 1,
        },
        KeyedRoleTestCase {
            description: "an admin key may not disable the last person admin",
            role: BuiltinRole::Admin,
            path: "/api/admin/people/{sole_admin}",
            body: r#""disable""#,
            expected_status: StatusCode::FORBIDDEN,
            expected_denials: 1,
        },
        KeyedRoleTestCase {
            description: "an admin key may not take the last person admin role away",
            role: BuiltinRole::Admin,
            path: "/api/admin/roles",
            body: r#"{"principal_id": "{sole_admin}", "role": "admin", "location_id": null, "target": null, "revoke": true}"#,
            expected_status: StatusCode::FORBIDDEN,
            expected_denials: 1,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Sqlite).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let sole_admin = create_principal(store, &owner(), "ada")
                .await
                .expect("person");
            grant_admin(store, &owner(), sole_admin)
                .await
                .expect("administrator");
            let person = create_principal(store, &owner(), "sam")
                .await
                .expect("person");
            let caller = service_account(store, "ops-bot", test_case.role).await;
            let target = service_account(store, "orders-deploy", BuiltinRole::Viewer).await;
            let fill = |text: &str| {
                text.replace("{target}", &target.account.principal_id.to_string())
                    .replace("{key}", &target.account.keys[0].key_id.to_string())
                    .replace("{person}", &person.to_string())
                    .replace("{sole_admin}", &sole_admin.to_string())
            };
            let body: Value = serde_json::from_str(&fill(test_case.body)).expect("body");
            let check = authenticate_service_key(store, &caller.key.0, chrono::Utc::now())
                .await
                .expect("authenticate");
            let ServiceKeyCheck::Accepted(identity) = check else {
                panic!("valid key rejected")
            };
            let (status, text) =
                post(store, identity.principal_id, &fill(test_case.path), &body).await;
            let denials = rows(store, "dgn_security_audit")
                .await
                .into_iter()
                .filter(|row| row["action"] == json!("authorization.denied"))
                .count();
            assert_eq!(
                (status, denials),
                (test_case.expected_status, test_case.expected_denials),
                "{}: {text}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
