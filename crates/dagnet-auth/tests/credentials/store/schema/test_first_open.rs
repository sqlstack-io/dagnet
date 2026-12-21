//! Processes that open a new SQLite store file at the same moment, such as a server and a client started together, each open it.

use crate::schema::helpers::concurrent_first_opens;
use crate::schema::test_types::FirstOpenTestCase;

#[test]
fn given_a_new_store_file_when_several_connections_open_it_at_once_then_each_opens_it() {
    let test_cases = [
        FirstOpenTestCase {
            description: "two openers, as a server and a client started together",
            openers: 2,
            rounds: 300,
            expected_failures: Vec::new(),
        },
        FirstOpenTestCase {
            description: "four openers",
            openers: 4,
            rounds: 150,
            expected_failures: Vec::new(),
        },
    ];
    for test_case in test_cases {
        let failures = concurrent_first_opens((test_case.openers, test_case.rounds));
        assert_eq!(
            failures, test_case.expected_failures,
            "{}",
            test_case.description
        );
    }
}
