//! A run core step costs the store the same at a small size and at a large one.

use crate::runs::cost_helpers::{batch_turn_costs, member_turn_cost};
use crate::runs::test_types::{BatchTurnCostTestCase, MemberTurnCostTestCase};
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;

#[test]
fn given_a_task_process_batch_of_50_or_500_node_results_when_the_server_applies_it_then_each_writer_turn_costs_the_same_keeps_their_order_and_a_resent_batch_is_stored_once()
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

#[test]
fn given_a_group_of_10_or_100_members_when_a_cancel_or_a_failed_seed_ends_them_then_each_writer_turn_reads_the_same_rows_and_one_pass_ends_every_member()
 {
    let test_cases = [
        MemberTurnCostTestCase {
            description: "SQLite: a person cancels the group",
            backend: Backend::Sqlite,
            members: (10, 100),
            cancelled: true,
            expected_every_member_ended: true,
        },
        MemberTurnCostTestCase {
            description: "SQLite: the seed fails",
            backend: Backend::Sqlite,
            members: (10, 100),
            cancelled: false,
            expected_every_member_ended: true,
        },
        MemberTurnCostTestCase {
            description: "PostgreSQL: a person cancels the group",
            backend: Backend::Postgres,
            members: (10, 100),
            cancelled: true,
            expected_every_member_ended: true,
        },
        MemberTurnCostTestCase {
            description: "PostgreSQL: the seed fails",
            backend: Backend::Postgres,
            members: (10, 100),
            cancelled: false,
            expected_every_member_ended: true,
        },
    ];
    for test_case in test_cases {
        let [few, many] = [test_case.members.0, test_case.members.1].map(|members| {
            run(async {
                let fixture = open_test_store(test_case.backend).await?;
                let cost = member_turn_cost(&fixture.store, (members, test_case.cancelled)).await;
                close_test_store(fixture).await;
                Some(cost)
            })
        });
        let (Some(few), Some(many)) = (few, many) else {
            continue;
        };
        assert!(
            many.0 <= 50,
            "{}: {} statements",
            test_case.description,
            many.0
        );
        assert_eq!(
            (many.0, many.1),
            (few.0, few.1),
            "{}: a writer turn issues the statements and reads the rows with 100 members it does with 10",
            test_case.description
        );
        assert_eq!(
            (few.2, many.2),
            (
                test_case.expected_every_member_ended,
                test_case.expected_every_member_ended
            ),
            "{}: the scheduler's next pass ends every member the turn left",
            test_case.description
        );
    }
}
