//! A run core step costs the store the same at a small size and at a large one.

use crate::runs::cost_helpers::batch_turn_costs;
use crate::runs::test_types::BatchTurnCostTestCase;
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;

#[test]
fn given_a_worker_batch_of_50_or_500_node_results_when_the_server_applies_it_then_each_writer_turn_costs_the_same_keeps_their_order_and_a_resent_batch_is_stored_once()
 {
    let test_cases = [
        BatchTurnCostTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            batches: (50, 500),
            expected_stored: true,
            expected_new_on_retry: 0,
            expected_ordered: true,
        },
        BatchTurnCostTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            batches: (50, 500),
            expected_stored: true,
            expected_new_on_retry: 0,
            expected_ordered: true,
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (few, many, ordered) = batch_turn_costs(&fixture.store, test_case.batches).await;
            assert_eq!(
                ordered, test_case.expected_ordered,
                "{}: a batch longer than a writer turn keeps its changes' times in order",
                test_case.description
            );
            assert_eq!(
                many.statements_per_turn, few.statements_per_turn,
                "{}: a writer turn of a 500-change batch issues the statements one of a 50-change batch does",
                test_case.description
            );
            assert_eq!(
                [&few, &many].map(|cost| (cost.new_on_first, cost.stored, cost.new_on_retry)),
                [(
                    true,
                    test_case.expected_stored,
                    test_case.expected_new_on_retry
                ); 2],
                "{}: the batch is new and stores every node result, and sent again stores nothing new",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
