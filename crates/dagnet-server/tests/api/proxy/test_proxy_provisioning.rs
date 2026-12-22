use crate::proxy::helpers::{ORIGIN, PUBLIC_HOST};
use crate::proxy::helpers::{USER_HEADER, proxy_login, rows, send_from_peer};
use crate::proxy::test_types::{ProxyPeerTrustTestCase, ProxyPeersDefaultTestCase};
use crate::store_helpers::{close_test_store, migrate_store, open_test_store, run};
use crate::store_test_types::Backend;
use axum::body::Body;
use dagnet_server::api::models::{HumanLogin, TrustedProxyAuthentication};
use dagnet_store::store::models::Parameter;
use reqwest::StatusCode;
use reqwest::header;
use serde_json::json;
#[test]
fn given_a_trusted_proxy_without_trusted_peers_when_configured_then_both_loopback_addresses_are_trusted()
 {
    let test_cases = [ProxyPeersDefaultTestCase {
        description: "a proxy on the same host connects over either loopback address",
        configuration: json!({"origin": ORIGIN}),
        expected_peers: &["127.0.0.1", "::1"],
    }];
    for test_case in test_cases {
        let settings: TrustedProxyAuthentication =
            serde_json::from_value(test_case.configuration).expect("proxy settings");

        let peers: Vec<String> = settings
            .trusted_peers
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(peers, test_case.expected_peers, "{}", test_case.description);
    }
}

#[test]
fn given_the_default_proxy_peers_when_an_identity_header_arrives_then_only_a_loopback_tcp_peer_signs_in()
 {
    let test_cases = [
        ProxyPeerTrustTestCase {
            description: "IPv4 loopback peer, the default proxy on the same host",
            login: proxy_login(&[]),
            peer: "127.0.0.1",
            forwarding_headers: &[],
            username: "orders-ipv4-loopback",
            expected_status: StatusCode::OK,
            expected_provisioned: true,
        },
        ProxyPeerTrustTestCase {
            description: "IPv6 loopback peer, the default proxy on the same host",
            login: proxy_login(&[]),
            peer: "::1",
            forwarding_headers: &[],
            username: "orders-ipv6-loopback",
            expected_status: StatusCode::OK,
            expected_provisioned: true,
        },
        ProxyPeerTrustTestCase {
            description: "IPv4-mapped loopback peer from a dual-stack listener",
            login: proxy_login(&[]),
            peer: "::ffff:127.0.0.1",
            forwarding_headers: &[],
            username: "orders-mapped-loopback",
            expected_status: StatusCode::OK,
            expected_provisioned: true,
        },
        ProxyPeerTrustTestCase {
            description: "IPv4 non-loopback peer not in trusted_peers",
            login: proxy_login(&[]),
            peer: "192.0.2.24",
            forwarding_headers: &[],
            username: "orders-ipv4-remote",
            expected_status: StatusCode::UNAUTHORIZED,
            expected_provisioned: false,
        },
        ProxyPeerTrustTestCase {
            description: "IPv6 non-loopback peer not in trusted_peers",
            login: proxy_login(&[]),
            peer: "2001:db8::24",
            forwarding_headers: &[],
            username: "orders-ipv6-remote",
            expected_status: StatusCode::UNAUTHORIZED,
            expected_provisioned: false,
        },
        ProxyPeerTrustTestCase {
            description: "IPv4-mapped non-loopback peer from a dual-stack listener",
            login: proxy_login(&[]),
            peer: "::ffff:192.0.2.24",
            forwarding_headers: &[],
            username: "orders-mapped-remote",
            expected_status: StatusCode::UNAUTHORIZED,
            expected_provisioned: false,
        },
        ProxyPeerTrustTestCase {
            description: "IPv4 non-loopback peer claiming a loopback client in forwarding headers",
            login: proxy_login(&[]),
            peer: "192.0.2.24",
            forwarding_headers: &[
                ("x-forwarded-for", "127.0.0.1"),
                ("x-real-ip", "127.0.0.1"),
                ("forwarded", "for=127.0.0.1"),
            ],
            username: "orders-ipv4-forwarded",
            expected_status: StatusCode::UNAUTHORIZED,
            expected_provisioned: false,
        },
        ProxyPeerTrustTestCase {
            description: "IPv6 non-loopback peer claiming a loopback client in forwarding headers",
            login: proxy_login(&[]),
            peer: "2001:db8::24",
            forwarding_headers: &[
                ("x-forwarded-for", "::1"),
                ("x-real-ip", "::1"),
                ("forwarded", "for=\"[::1]\""),
            ],
            username: "orders-ipv6-forwarded",
            expected_status: StatusCode::UNAUTHORIZED,
            expected_provisioned: false,
        },
        ProxyPeerTrustTestCase {
            description: "password sign-in without [trusted_proxy], header from IPv4 loopback",
            login: HumanLogin::Password(format!("https://{PUBLIC_HOST}")),
            peer: "127.0.0.1",
            forwarding_headers: &[],
            username: "orders-password-ipv4",
            expected_status: StatusCode::UNAUTHORIZED,
            expected_provisioned: false,
        },
        ProxyPeerTrustTestCase {
            description: "password sign-in without [trusted_proxy], header from IPv6 loopback",
            login: HumanLogin::Password(format!("https://{PUBLIC_HOST}")),
            peer: "::1",
            forwarding_headers: &[],
            username: "orders-password-ipv6",
            expected_status: StatusCode::UNAUTHORIZED,
            expected_provisioned: false,
        },
    ];
    run(async {
        let Some(fixture) = open_test_store(Backend::Sqlite).await else {
            return;
        };
        let store = &fixture.store;
        migrate_store(store).await.expect("migrate");
        for test_case in test_cases {
            let request = axum::http::Request::get("/api/control/bootstrap")
                .header(header::HOST, PUBLIC_HOST)
                .header("x-forwarded-host", PUBLIC_HOST)
                .header(USER_HEADER, test_case.username);
            let request = test_case
                .forwarding_headers
                .iter()
                .fold(request, |request, (name, value)| {
                    request.header(*name, *value)
                });
            let request = request.body(Body::empty()).expect("request");

            let response = send_from_peer(store, test_case.login, (test_case.peer, request)).await;

            assert_eq!(
                response.status(),
                test_case.expected_status,
                "{}",
                test_case.description
            );
            assert_eq!(
                rows(
                    store,
                    "SELECT COUNT(*) AS people FROM dgn_principals WHERE name = $1",
                    vec![Parameter::Text(test_case.username.into())],
                )
                .await,
                json!([{"people": i64::from(test_case.expected_provisioned)}]),
                "{}: provisioned",
                test_case.description
            );
        }
        close_test_store(fixture).await;
    });
}
