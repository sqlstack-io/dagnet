//! A location runs a delivery pass on a timer, reports each pass's finding as its target's health and says what a pass copied or why it stopped; its environment may set the interval within bounds.

use std::collections::VecDeque;
use std::time::Duration;

use dagnet_server::recall_delivery::constants::RECALL_DELIVERY_MAX_SECONDS;
use dagnet_server::recall_delivery::main::recall_delivery_seconds::recall_delivery_seconds;
use dagnet_server::recall_delivery::main::run_recall_deliveries::run_recall_deliveries;
use dagnet_server::recall_delivery::models::RecallDeliveryReport;

use crate::recall_delivery::helpers::ScriptedLocation;
use crate::recall_delivery::test_types::DeliverySecondsTestCase;

#[test]
fn given_a_pass_interval_in_the_environment_when_it_is_read_then_only_whole_seconds_within_bounds_are_taken()
 {
    let max = Box::leak(RECALL_DELIVERY_MAX_SECONDS.to_string().into_boxed_str());
    let over = Box::leak(
        (RECALL_DELIVERY_MAX_SECONDS + 1)
            .to_string()
            .into_boxed_str(),
    );
    let test_cases = [
        DeliverySecondsTestCase {
            description: "unset keeps the default",
            value: None,
            expected: Ok(None),
        },
        DeliverySecondsTestCase {
            description: "one second",
            value: Some("1".to_owned()),
            expected: Ok(Some(1)),
        },
        DeliverySecondsTestCase {
            description: "the longest interval",
            value: Some(RECALL_DELIVERY_MAX_SECONDS.to_string()),
            expected: Ok(Some(RECALL_DELIVERY_MAX_SECONDS)),
        },
        DeliverySecondsTestCase {
            description: "no interval",
            value: Some("0".to_owned()),
            expected: Err(()),
        },
        DeliverySecondsTestCase {
            description: "past the longest interval",
            value: Some((RECALL_DELIVERY_MAX_SECONDS + 1).to_string()),
            expected: Err(()),
        },
        DeliverySecondsTestCase {
            description: "not a number",
            value: Some("5m".to_owned()),
            expected: Err(()),
        },
    ];
    for test_case in test_cases {
        let read = recall_delivery_seconds(
            "DELIVERY_SECONDS",
            test_case.value.ok_or(std::env::VarError::NotPresent),
        );
        assert_eq!(
            read.as_ref().map_err(|_| ()).copied(),
            test_case.expected,
            "{}",
            test_case.description
        );
        if let Err(error) = read {
            assert!(
                error.to_string().contains("DELIVERY_SECONDS"),
                "{}: {error}",
                test_case.description
            );
        }
    }
}

#[test]
fn given_passes_on_a_timer_when_they_run_then_each_finding_is_reported_and_copies_and_failures_are_said()
 {
    let copied = RecallDeliveryReport {
        missing: 1,
        delivered: 2,
        ..RecallDeliveryReport::default()
    };
    let idle = RecallDeliveryReport::default();
    let mut location = ScriptedLocation {
        passes: VecDeque::from([
            Some(Err("the location interpreter did not start".to_owned())),
            None,
            Some(Ok(copied.clone())),
            Some(Ok(idle.clone())),
        ]),
        reported: Vec::new(),
        said: std::sync::Mutex::default(),
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(async {
            let _ = tokio::time::timeout(
                Duration::from_secs(6),
                run_recall_deliveries(&mut location, Some(1)),
            )
            .await;
        });
    assert_eq!(
        location.reported,
        [
            RecallDeliveryReport {
                error: Some("the location interpreter did not start".to_owned()),
                ..RecallDeliveryReport::default()
            },
            copied,
            idle,
        ]
    );
    assert_eq!(
        *location.said.lock().expect("said"),
        [
            "Recall delivery stopped: the location interpreter did not start; 0 finished-run invocations wait for the next pass.\n",
            "Recall delivery copied 2 finished-run invocations to the target's store; 1 still missing.\n",
        ]
    );
}
