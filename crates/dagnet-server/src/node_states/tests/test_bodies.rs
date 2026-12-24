//! However many people read one version of a target's node states, the cache builds its snapshot's catalog and node list once per snapshot and its states body once per version.

use crate::node_states::tests::helpers::built_bodies_in_own_process;
use crate::node_states::tests::test_types::BuiltBodiesTestCase;

#[test]
fn given_many_readers_of_one_version_when_they_read_node_states_then_each_body_is_built_once() {
    let test_cases = [
        BuiltBodiesTestCase {
            description: "one reader",
            readers: 1,
            expected_bodies: ([1, 1, 1], [0, 0, 1]),
        },
        BuiltBodiesTestCase {
            description: "fifty readers at once",
            readers: 50,
            expected_bodies: ([1, 1, 1], [0, 0, 1]),
        },
    ];
    for test_case in test_cases {
        let Some(built) = built_bodies_in_own_process(test_case.readers) else {
            return;
        };
        assert_eq!(
            built, test_case.expected_bodies,
            "{}",
            test_case.description
        );
    }
}
