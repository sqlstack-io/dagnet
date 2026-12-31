#[path = "helpers.rs"]
mod helpers;
#[path = "test_types.rs"]
mod test_types;
use crate::sandbox_workers::_helpers::cleanup::tests::test_types::{
    CleanupTestCase, RetentionTestCase,
};
use crate::sandbox_workers::models::DockerSandboxWorker;
use serde_json::json;

#[test]
fn given_failed_container_retention_when_loading_configuration_then_only_fixed_durations_are_allowed()
 {
    let test_cases = [
        RetentionTestCase {
            description: "default",
            value: None,
            expected_seconds: Ok(3600),
        },
        RetentionTestCase {
            description: "immediate",
            value: Some("0s"),
            expected_seconds: Ok(0),
        },
        RetentionTestCase {
            description: "hours and minutes",
            value: Some("2h5m"),
            expected_seconds: Ok(7500),
        },
        RetentionTestCase {
            description: "negative",
            value: Some("-1h"),
            expected_seconds: Err(()),
        },
    ];
    for test_case in test_cases {
        let mut config = json!({"location":"orders","target":"dev","server_url":"http://localhost", "slots":1,"socket":"docker.sock","location_container":"orders","executable":"jobs"});
        config
            .as_object_mut()
            .expect("worker configuration")
            .extend(
                test_case
                    .value
                    .map(|value| ("failed_container_retention".to_owned(), json!(value))),
            );
        let seconds = serde_json::from_value::<DockerSandboxWorker>(config)
            .map(|w| w.failed_container_retention_seconds)
            .map_err(|_| ());
        assert_eq!(
            seconds, test_case.expected_seconds,
            "{}",
            test_case.description
        );
    }
}

#[test]
#[ignore = "requires a disposable container daemon"]
fn given_more_runs_than_locks_when_workers_exit_then_settled_containers_are_removed() {
    let test_cases = [CleanupTestCase {
        description: "legacy and labeled workers",
        runs: 40,
        expected_remaining: 0,
    }];
    for test_case in test_cases {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("async test runtime");
        let count = runtime
            .block_on(helpers::remaining(test_case.runs))
            .expect("worker cleanup");
        assert_eq!(
            count, test_case.expected_remaining,
            "{}",
            test_case.description
        );
    }
}
