//! Real cross-replica exchange, atomic audit rollback and live password/session revocation.

use dagnet_core::digest::main::sha256_hex::sha256_hex;
use futures_util::future::join_all;
use uuid::Uuid;

use crate::authorization::test_types::{CliLoginTestCase, OidcLoginTestCase};
use crate::fault_helpers::{install_fault, remove_fault};
use crate::fault_types::TransactionFault;
use crate::store_helpers::migrate_store;
use crate::store_helpers::{close_store, close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_auth::credentials::main::identities::create_principal::create_principal;
use dagnet_auth::credentials::main::sessions::login_password::login_password;
use dagnet_auth::credentials::main::sessions::revoke_session::revoke_session;
use dagnet_auth::credentials::main::sessions::set_password::set_password;
use dagnet_auth::credentials::models::{AuditContext, PasswordAuthority, PasswordLogin};
use dagnet_auth::credentials::{
    main::{
        audit::reserve_authentication_attempt::reserve_authentication_attempt,
        cli_login::{
            approve_login::approve_login, claim_login::claim_login, start_login::start_login,
        },
        sessions::{
            authenticate_session::authenticate_session, claim_oidc_flow::claim_oidc_flow,
            create_oidc_flow::create_oidc_flow,
        },
    },
    models::{
        AuthenticatedPerson, AuthenticationAttempt, ClaimedLogin, OidcFlowStart, SessionAccess,
    },
};
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{Parameter, TransactionMode};
use serde_json::Value;
#[test]
fn given_browser_approved_cli_login_when_exchange_races_or_authority_changes_then_credentials_stay_single_use_atomic_and_live()
 {
    let test_cases = [
        CliLoginTestCase {
            description: "SQLite single-use browser handoff",
            backend: Backend::Sqlite,
            expected_exchanges: 1,
        },
        CliLoginTestCase {
            description: "PostgreSQL single-use browser handoff",
            backend: Backend::Postgres,
            expected_exchanges: 1,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("migrate");
            let replica = crate::store_helpers::open_store(&fixture.address)
                .await
                .expect("replica");
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/credentials/fixtures/cli_login.json");
            let input: Value =
                serde_json::from_str(&std::fs::read_to_string(path).expect("fixture"))
                    .expect("inputs");
            let password = input["password"].as_str().expect("password");
            let replacement = input["replacement"].as_str().expect("replacement");
            let context = AuditContext {
                actor: "test-admin".into(),
                granting_role: "admin".into(),
                request_id: Uuid::now_v7(),
                ip_address: Some("127.0.0.1".parse().expect("peer")),
            };
            let person = create_principal(store, &context, "orders-reader")
                .await
                .expect("person");
            set_password(
                store,
                &context,
                PasswordAuthority::Operator(person),
                password,
            )
            .await
            .expect("password");
            let PasswordLogin::Authenticated(browser) =
                login_password(store, &context, ("orders-reader", password))
                    .await
                    .expect("browser login")
            else {
                panic!("browser credentials");
            };

            let secret = input["client_secret"].as_str().expect("fixture");
            let digest = sha256_hex(secret.as_bytes());
            let approver = AuthenticatedPerson(person, Some(browser.identity.session_id));
            let id =
                |code: &str| Uuid::parse_str(code.split_once('.').expect("flow").0).expect("id");
            let cancelled = start_login(store, &context, &digest)
                .await
                .expect("cancel flow")
                .browser_code;
            assert!(
                approve_login(&replica, &context, approver, (&cancelled, false))
                    .await
                    .expect("cancel")
            );
            assert!(matches!(
                claim_login(store, &context, (id(&cancelled), secret))
                    .await
                    .expect("cancelled"),
                ClaimedLogin::Unavailable
            ));
            let expired = start_login(store, &context, &digest)
                .await
                .expect("expire flow")
                .browser_code;
            let expired_id = id(&expired);
            let transaction = begin(store, TransactionMode::Write)
                .await
                .expect("expiry fence");
            let expired_at = transaction.now - chrono::Duration::seconds(1);
            let (transaction, _) = query(
                transaction,
                "UPDATE dgn_cli_login_flows SET expires_at=$2 WHERE flow_id=$1",
                vec![Parameter::Id(expired_id), Parameter::Time(expired_at)],
            )
            .await
            .expect("elapsed expiry");
            commit(transaction).await.expect("commit expiry");

            assert!(
                !approve_login(&replica, &context, approver, (&expired, true))
                    .await
                    .expect("expired")
            );
            assert!(matches!(
                claim_login(store, &context, (expired_id, secret))
                    .await
                    .expect("expired"),
                ClaimedLogin::Unavailable
            ));
            let code = start_login(store, &context, &digest)
                .await
                .expect("start")
                .browser_code;
            let exchange = (id(&code), secret);
            assert!(matches!(
                claim_login(&replica, &context, exchange)
                    .await
                    .expect("pending"),
                ClaimedLogin::Pending
            ));
            assert!(
                approve_login(&replica, &context, approver, (&code, true))
                    .await
                    .expect("approve")
            );
            assert!(
                !approve_login(store, &context, approver, (&code, true))
                    .await
                    .expect("no replay")
            );
            assert!(matches!(
                claim_login(store, &context, (id(&code), "other"))
                    .await
                    .expect("wrong client"),
                ClaimedLogin::Unavailable
            ));
            let fault = TransactionFault {
                description: "CLI exchange audit rollback",
                table: "dgn_security_audit",
                operation: "INSERT",
                condition: "WHEN NEW.action='cli.login.exchanged'",
                sqlite_body: "SELECT RAISE(ABORT, 'CLI exchange audit failed')",
                postgres_body: "RAISE EXCEPTION 'CLI exchange audit failed'",
            };
            install_fault(store, &fault).await;

            assert!(claim_login(&replica, &context, exchange).await.is_err());
            remove_fault(store, &fault).await;
            let outcomes = join_all(
                [store, &replica, store, &replica]
                    .map(|connection| claim_login(connection, &context, exchange)),
            )
            .await;
            assert_eq!(
                outcomes
                    .iter()
                    .filter(|result| matches!(result, Ok(ClaimedLogin::Unavailable)))
                    .count(),
                outcomes.len() - test_case.expected_exchanges,
                "{}",
                test_case.description
            );
            let issued = outcomes
                .into_iter()
                .find_map(|result| {
                    let ClaimedLogin::Authenticated(session) = result.expect("claim") else {
                        return None;
                    };
                    Some(session)
                })
                .expect("one session");
            assert_eq!(issued.identity.principal_id, person);
            assert_eq!(
                authenticate_session(store, &browser.bearer, SessionAccess::Read)
                    .await
                    .expect("fixed browser expiry"),
                Some(browser.identity.clone())
            );
            let tx = begin(store, TransactionMode::Write).await.expect("writer");
            let now = tx.now;
            let (tx, _) = query(
                tx,
                "UPDATE dgn_sessions SET expires_at=$2 WHERE session_id=$1",
                vec![
                    Parameter::Id(issued.identity.session_id),
                    Parameter::Time(now + chrono::Duration::minutes(1)),
                ],
            )
            .await
            .expect("near expiry");
            commit(tx).await.expect("commit");
            let invalid = format!("{}.{}", issued.identity.session_id, "0".repeat(64));
            assert!(
                authenticate_session(&replica, &invalid, SessionAccess::Read)
                    .await
                    .expect("invalid bearer")
                    .is_none()
            );
            let tx = begin(store, TransactionMode::Read).await.expect("reader");
            let (tx, rows) = query(
                tx,
                "SELECT session_id FROM dgn_sessions WHERE session_id=$1 AND expires_at<$2",
                vec![
                    Parameter::Id(issued.identity.session_id),
                    Parameter::Time(now + chrono::Duration::minutes(2)),
                ],
            )
            .await
            .expect("failed authentication did not refresh");
            commit(tx).await.expect("commit");
            assert_eq!(rows.len(), 1);
            let refreshed = authenticate_session(store, &issued.bearer, SessionAccess::Read)
                .await
                .expect("authenticate")
                .expect("still active");
            assert_eq!(refreshed.session_id, issued.identity.session_id);
            assert_eq!(refreshed.principal_id, person);
            assert!(refreshed.expires_at >= now + chrono::Duration::minutes(59));
            assert!(refreshed.expires_at <= now + chrono::Duration::minutes(61));
            let revoked = start_login(store, &context, &digest)
                .await
                .expect("start")
                .browser_code;
            assert!(
                approve_login(&replica, &context, approver, (&revoked, true))
                    .await
                    .expect("approve")
            );
            let (transaction, _) = revoke_session(
                begin(store, TransactionMode::Write).await.expect("begin"),
                &context,
                (person, Some(browser.identity.session_id)),
            )
            .await
            .expect("revoke");
            commit(transaction).await.expect("commit");
            assert!(matches!(
                claim_login(&replica, &context, (id(&revoked), secret))
                    .await
                    .expect("revoked"),
                ClaimedLogin::Unavailable
            ));
            set_password(
                store,
                &context,
                PasswordAuthority::Operator(person),
                replacement,
            )
            .await
            .expect("replace");
            assert!(
                authenticate_session(&replica, &issued.bearer, SessionAccess::Read)
                    .await
                    .expect("revoked")
                    .is_none()
            );
            close_store(replica).await;
            close_test_store(fixture).await;
        });
    }
}
#[test]
fn given_oidc_login_attempts_when_alternating_replicas_then_the_peer_limit_is_shared() {
    let test_cases = [
        OidcLoginTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_allowed: 20,
        },
        OidcLoginTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_allowed: 20,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let store = &fixture.store;
            migrate_store(store).await.expect("schema");
            let replica = crate::store_helpers::open_store(&fixture.address)
                .await
                .expect("replica");
            let context = AuditContext {
                actor: "browser".into(),
                granting_role: "none".into(),
                request_id: Uuid::now_v7(),
                ip_address: Some("127.0.0.1".parse().expect("loopback")),
            };
            let flow = OidcFlowStart {
                state: openidconnect::CsrfToken::new_random(),
                browser: openidconnect::CsrfToken::new_random(),
                nonce: openidconnect::Nonce::new_random(),
                pkce_verifier: openidconnect::PkceCodeChallenge::new_random_sha256().1,
            };
            create_oidc_flow(store, &context, "orders", &flow)
                .await
                .expect("start");
            let pair = (flow.state.secret().as_str(), flow.browser.secret().as_str());
            for (config, values) in [
                ("other", pair),
                ("orders", (pair.0, "other")),
                ("orders", ("other", pair.1)),
            ] {
                assert!(
                    claim_oidc_flow(&replica, &context, config, values)
                        .await
                        .expect("binding")
                        .is_none()
                );
            }
            let claimed = claim_oidc_flow(&replica, &context, "orders", pair)
                .await
                .expect("valid")
                .expect("flow");
            assert_eq!(claimed.nonce.secret(), flow.nonce.secret());
            assert_eq!(claimed.pkce_verifier.secret(), flow.pkce_verifier.secret());
            assert!(
                claim_oidc_flow(store, &context, "orders", pair)
                    .await
                    .expect("replay")
                    .is_none()
            );
            for index in 0..test_case.expected_allowed + 2 {
                let (_, allowed) = reserve_authentication_attempt(
                    [store, &replica][index % 2],
                    &context,
                    AuthenticationAttempt::IdentityProvider,
                )
                .await
                .expect("reserve");
                assert_eq!(
                    allowed,
                    index < test_case.expected_allowed,
                    "{}: {index}",
                    test_case.description
                );
            }
            close_store(replica).await;
            close_test_store(fixture).await;
        });
    }
}
