use crate::proxy::helpers::{bootstrap, owner, send_from_peer, service_account};
use crate::proxy::test_types::{KeyOnlyTestCase, ProxyKeyTestCase};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use axum::http::StatusCode;
use dagnet_auth::access::models::BuiltinRole;
use dagnet_auth::credentials::main::identities::create_principal::create_principal;
use dagnet_server::api::models::{HumanLogin, TrustedProxyAuthentication, UnknownProxyUsers};
use std::collections::{BTreeMap, BTreeSet};
#[test]
fn given_a_trusted_proxy_when_a_request_carries_the_identity_header_then_only_proxy_peers_are_trusted_and_a_key_wins()
 {
    let test_cases = [
        ProxyKeyTestCase {
            description: "a direct request with the identity header is not trusted",
            trusted_peer: "192.0.2.10",
            keyed: false,
            expected_status: StatusCode::UNAUTHORIZED,
            expected_identity: |_, _| None,
        },
        ProxyKeyTestCase {
            description: "a direct keyed request is its service account, whatever the header says",
            trusted_peer: "192.0.2.10",
            keyed: true,
            expected_status: StatusCode::OK,
            expected_identity: |_, account| Some(account),
        },
        ProxyKeyTestCase {
            description: "the proxy's request is the person it names",
            trusted_peer: "::ffff:127.0.0.1",
            keyed: false,
            expected_status: StatusCode::OK,
            expected_identity: |person, _| Some(person),
        },
        ProxyKeyTestCase {
            description: "a keyed request through the proxy is still the service account",
            trusted_peer: "::ffff:127.0.0.1",
            keyed: true,
            expected_status: StatusCode::OK,
            expected_identity: |_, account| Some(account),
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
            let deploy = service_account(store, "orders-deploy", BuiltinRole::Developer).await;
            let login = HumanLogin::TrustedProxy(TrustedProxyAuthentication {
                allowed_hosts: Vec::new(),
                origin: "https://control.example.com".into(),
                trusted_peers: BTreeSet::from([test_case.trusted_peer.parse().expect("peer")]),
                identities: BTreeMap::from([("ada".into(), ada)]),
                username_header: Some("X-SQB-User".into()),
                display_name_header: None,
                email_header: None,
                unknown_users: UnknownProxyUsers::Reject,
                proxy_logout_url: None,
            });
            let request = bootstrap(
                crate::proxy::helpers::PUBLIC_HOST,
                Some("ada"),
                test_case.keyed.then_some(("Bearer", deploy.key.0.as_str())),
            );
            let response = send_from_peer(store, login, ("127.0.0.1", request)).await;
            let status = response.status();
            let bytes = axum::body::to_bytes(response.into_body(), 4096)
                .await
                .expect("identity");
            let actual = std::str::from_utf8(&bytes)
                .ok()
                .and_then(|text| text.parse::<uuid::Uuid>().ok());
            let expected = (test_case.expected_identity)(ada, deploy.account.principal_id);
            assert_eq!(
                (status, actual),
                (test_case.expected_status, expected),
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_server_without_sign_in_when_person_routes_are_called_then_only_service_keys_get_in() {
    let test_cases = [
        KeyOnlyTestCase {
            description: "a mixed-case bearer scheme authenticates the service account",
            scheme: Some("bEaReR"),
            expected_status: StatusCode::OK,
            expected_cache_control: "no-store",
        },
        KeyOnlyTestCase {
            description: "a valid key under another scheme is refused",
            scheme: Some("Basic"),
            expected_status: StatusCode::UNAUTHORIZED,
            expected_cache_control: "no-store",
        },
        KeyOnlyTestCase {
            description: "a request without a key is refused",
            scheme: None,
            expected_status: StatusCode::UNAUTHORIZED,
            expected_cache_control: "no-store",
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(Backend::Sqlite).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let deploy = service_account(store, "orders-deploy", BuiltinRole::Viewer).await;
            let request = bootstrap(
                "10.20.30.40:8000",
                None,
                test_case
                    .scheme
                    .map(|scheme| (scheme, deploy.key.0.as_str())),
            );
            let response = send_from_peer(store, HumanLogin::None, ("127.0.0.1", request)).await;
            assert_eq!(
                (
                    response.status(),
                    response
                        .headers()
                        .get("cache-control")
                        .and_then(|v| v.to_str().ok())
                ),
                (
                    test_case.expected_status,
                    Some(test_case.expected_cache_control)
                ),
                "{}",
                test_case.description
            );

            close_test_store(fixture).await;
        });
    }
}
