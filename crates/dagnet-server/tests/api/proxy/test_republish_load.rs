//! A large asset republish under request load keeps `/livez` answering, builds the new snapshot's catalog, node list and states once however many people read them, and leaves no transaction idle: a sampler on its own thread may see no session idle between the same two statements for more than 5 of its 50 ms samples, the 250 ms limit counted in the sampler's own turns, so a paused process or database server, which pauses the sampler too, can't fail it.

use crate::proxy::republish_load::measured_in_own_process;
use crate::proxy::test_types::RepublishLoadTestCase;

#[cfg(target_os = "linux")]
#[test]
fn given_a_large_asset_project_when_it_republishes_under_request_load_then_livez_answers_and_bodies_and_transactions_stay_bounded()
 {
    let test_cases = [RepublishLoadTestCase {
        description: "2,300 assets republished while people read their node states",
        nodes: 2300,
        expected_bodies: [1, 1, 1],
        expected_slowest_livez_ms_at_most: 1000,
        expected_idle_samples_at_most: 5,
    }];
    for test_case in test_cases {
        let Some(observed) = measured_in_own_process(
            concat!(
                module_path!(),
                "::given_a_large_asset_project_when_it_republishes_under_request_load_then_livez_answers_and_bodies_and_transactions_stay_bounded"
            ),
            test_case.nodes,
        ) else {
            continue;
        };
        eprintln!("{}: {observed:?}", test_case.description);
        assert!(
            observed.caught_up && observed.livez_answers > 0,
            "{}: node states caught up {}, /livez answered {} times",
            test_case.description,
            observed.caught_up,
            observed.livez_answers
        );
        assert!(
            observed.slowest_livez_ms <= test_case.expected_slowest_livez_ms_at_most,
            "{}: /livez took {} ms",
            test_case.description,
            observed.slowest_livez_ms
        );
        assert_eq!(
            observed.bodies, test_case.expected_bodies,
            "{}: catalogs, node-list bodies and states bodies the republish built",
            test_case.description
        );
        assert!(
            observed.idle_samples <= test_case.expected_idle_samples_at_most,
            "{}: {} samples 50 ms apart saw one session idle in a transaction, for {} ms",
            test_case.description,
            observed.idle_samples,
            observed.longest_idle_in_transaction_ms
        );
    }
}
