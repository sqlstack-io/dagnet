use crate::task_process::{
    main::retry_through_outage::retry_through_outage,
    models::{Grace, Unsent},
    tests::test_types::RetryTestCase,
};
use dagnet_api::api::errors::ClientError;
use reqwest::StatusCode;
use std::{sync::atomic::AtomicBool, time::Duration};

#[test]
fn given_a_task_process_when_the_control_server_restarts_then_retry_only_within_the_claim_grace() {
    let test_cases = [
        RetryTestCase {
            description: "server restarts",
            status: StatusCode::BAD_GATEWAY,
            lost: false,
            grace_seconds: 10,
            expected_attempts: 2,
            expected_outage: false,
        },
        RetryTestCase {
            description: "busy writer",
            status: StatusCode::SERVICE_UNAVAILABLE,
            lost: false,
            grace_seconds: 10,
            expected_attempts: 2,
            expected_outage: false,
        },
        RetryTestCase {
            description: "claim lost",
            status: StatusCode::SERVICE_UNAVAILABLE,
            lost: true,
            grace_seconds: 10,
            expected_attempts: 1,
            expected_outage: true,
        },
        RetryTestCase {
            description: "grace exhausted",
            status: StatusCode::GATEWAY_TIMEOUT,
            lost: false,
            grace_seconds: 0,
            expected_attempts: 1,
            expected_outage: true,
        },
        RetryTestCase {
            description: "replaced claim",
            status: StatusCode::GONE,
            lost: false,
            grace_seconds: 10,
            expected_attempts: 1,
            expected_outage: false,
        },
    ];
    for test_case in test_cases {
        let mut attempts = 0;
        let grace = Grace {
            period: Duration::from_secs(test_case.grace_seconds),
            variable: "TEST_GRACE",
        };
        let result = retry_through_outage((grace, &AtomicBool::new(test_case.lost)), || {
            attempts += 1;
            (attempts > 1)
                .then_some(())
                .ok_or(ClientError::Rejected(test_case.status))
        });
        assert_eq!(
            (
                attempts,
                result.is_ok(),
                matches!(result, Err(Unsent::Outage { .. }))
            ),
            (
                test_case.expected_attempts,
                test_case.expected_attempts == 2,
                test_case.expected_outage
            ),
            "{}",
            test_case.description
        );
    }
}
