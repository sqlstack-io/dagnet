//! Identities at the boundary between host sign-in and stored permissions.
use crate::{
    actions::Action,
    helpers::{owner, rows, service_account},
    store_helpers::{
        close_store, close_test_store, migrate_store, open_store, open_test_store, run,
    },
    store_test_types::Backend,
    test_types::PeopleTestCase,
};
use dagnet_auth::{
    access::{
        main::{
            administrators::change_administrator::change_administrator,
            people::{
                bootstrap_user::bootstrap_user, create_password_person::create_password_person,
                resolve_proxy_person::resolve_proxy_person,
            },
        },
        models::{AdministratorChange, BuiltinRole, ProxyPerson},
    },
    credentials::{
        main::sessions::{
            authenticate_bound_person::authenticate_bound_person, login_password::login_password,
        },
        models::PasswordLogin,
    },
};
use serde_json::json;

#[test]
fn given_proxy_bindings_when_provisioning_then_only_enabled_people_can_sign_in() {
    let test_cases = [
        PeopleTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_role: "viewer",
        },
        PeopleTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_role: "viewer",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let replica = open_store(&fixture.address).await.expect("replica");
            let admin = bootstrap_user(store, &owner(), "Ada").await.expect("admin");
            let machine = service_account(store, "order-sync", BuiltinRole::Admin).await;
            let prefix = b"dgn:";
            for (request, expected) in [
                (("orders", None, false), ProxyPerson::Refused),
                (
                    ("orders", Some(machine.account.principal_id), true),
                    ProxyPerson::Refused,
                ),
                (("orders", Some(admin), false), ProxyPerson::Person(admin)),
                (("ada", None, true), ProxyPerson::NameTaken),
            ] {
                assert_eq!(
                    resolve_proxy_person(store, &owner(), request, prefix)
                        .await
                        .expect("binding"),
                    expected,
                    "{}",
                    test_case.description
                );
            }
            let ProxyPerson::Person(id) =
                resolve_proxy_person(store, &owner(), ("orders", None, true), prefix)
                    .await
                    .expect("provision")
            else {
                panic!("no person")
            };
            assert_eq!(
                resolve_proxy_person(&replica, &owner(), ("orders", None, false), prefix)
                    .await
                    .expect("existing"),
                ProxyPerson::Person(id)
            );
            let roles = rows(&replica, "dgn_role_assignments").await;
            assert_eq!(
                roles
                    .iter()
                    .filter(|r| r["principal_id"] == json!(id))
                    .map(|r| &r["role_key"])
                    .collect::<Vec<_>>(),
                [test_case.expected_role]
            );
            change_administrator::<Action>(
                store,
                (&owner(), admin),
                (id, AdministratorChange::Disable),
            )
            .await
            .expect("disable");
            assert_eq!(
                resolve_proxy_person(&replica, &owner(), ("orders", None, true), prefix)
                    .await
                    .expect("disabled"),
                ProxyPerson::Refused
            );
            close_store(replica).await;
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_password_person_when_bound_groups_change_then_only_the_latest_memberships_remain() {
    let test_cases = [
        PeopleTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_role: "developer",
        },
        PeopleTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_role: "developer",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let admin = bootstrap_user(store, &owner(), "ada").await.expect("admin");
            let password = "test password for order support";
            let request = ("support", password, Some(BuiltinRole::Developer));
            let person = create_password_person::<Action>(store, (&owner(), admin), request)
                .await
                .expect("create");
            let PasswordLogin::Authenticated(session) = login_password(
                store,
                &dagnet_auth::credentials::models::AuditContext {
                    ip_address: Some("127.0.0.1".parse().expect("loopback")),
                    ..owner()
                },
                ("support", password),
            )
            .await
            .expect("login") else {
                panic!("password refused")
            };
            assert_eq!(
                session.identity.principal_id, person,
                "{}",
                test_case.description
            );
            for (actor, input) in [
                (person, ("other", password, None)),
                (admin, ("other", "short", None)),
                (admin, request),
            ] {
                assert!(
                    create_password_person::<Action>(store, (&owner(), actor), input)
                        .await
                        .is_err()
                );
            }
            let roles = rows(store, "dgn_role_assignments").await;
            assert_eq!(
                roles
                    .iter()
                    .filter(|r| r["principal_id"] == json!(person))
                    .map(|r| &r["role_key"])
                    .collect::<Vec<_>>(),
                [test_case.expected_role]
            );
            for group in ["orders", "products"] {
                authenticate_bound_person(store, &owner(), (person, &[group.into(), group.into()]))
                    .await
                    .expect("sign in")
                    .expect("enabled");
                let groups = rows(store, "dgn_person_groups").await;
                assert_eq!(groups.len(), 1);
                assert_eq!(groups[0]["group_name"], group);
            }
            close_test_store(fixture).await;
        });
    }
}
