//! A silent database must be visible in server health even without an incoming request.
use crate::silence::silenceable_store;
use crate::store_helpers::{close_test_store, run};
use crate::test_types::SilentProbeTestCase;
use dagnet_server::health::models::Liveness;
use dagnet_server::health::models::ServerHealth;
use dagnet_store::causes::models::ControlCauseCase;
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::models::TransactionMode;
use dagnet_store::store::testing::with_answer_deadline;
use std::time::Duration;
#[test]
fn given_a_control_database_that_stops_answering_when_the_health_probe_reads_it_then_health_says_it_is_unreachable()
 {
    let test_cases = [SilentProbeTestCase {
        description: "both of the probe's reads go unanswered",
        expected_cause: Some(ControlCauseCase::Unreachable),
    }];
    for test_case in test_cases {
        run(with_answer_deadline(Duration::from_millis(500), async {
            let Some((fixture, store, proxy)) = silenceable_store().await else {
                return;
            };
            begin(&store, TransactionMode::Read)
                .await
                .expect("the pool's connection opens before the database goes silent");
            proxy.silence.send_replace(true);
            let health = ServerHealth::new("test", false);
            let (_stop, stopped) = tokio::sync::watch::channel(false);

            tokio::select! {
                () = dagnet_server::health::main::probe_control_database::probe_control_database(Liveness::from(store), health.clone(), stopped) => {},
                () = tokio::time::sleep(Duration::from_secs(4)) => {},
            }

            assert_eq!(
                health.control_cause().map(|cause| cause.case),
                test_case.expected_cause,
                "{}",
                test_case.description
            );
            proxy.task.abort();
            close_test_store(fixture).await;
        }));
    }
}
