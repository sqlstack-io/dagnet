//! A location runs a delivery pass on a timer, reports each pass's finding as its target's health and says what a pass copied or why it stopped; its environment may set the interval within bounds.

use std::collections::VecDeque;

use dagnet_server::recall_delivery::constants::RECALL_DELIVERY_MAX_SECONDS;
use dagnet_server::recall_delivery::models::RecallDeliveryReport;

use crate::recall_delivery::helpers::{SECONDS_VARIABLE, read_seconds, run_timer};
use crate::recall_delivery::test_types::{
    DeliverySecondsTestCase, DeliveryTimerTestCase, ScriptedLocation,
};

#[test]
fn given_a_pass_interval_in_the_environment_when_it_is_read_then_only_whole_seconds_within_bounds_are_taken()
 {
    let refused = format!(
        "invalid control-plane data: {SECONDS_VARIABLE} must be a whole number of seconds from 1 \
         to 600; passes further apart skip runs when copying them to the target's Recall store"
    );
    let test_cases = [
        DeliverySecondsTestCase {
            description: "unset keeps the default",
            value: None,
            expected_seconds: Ok(None),
        },
        DeliverySecondsTestCase {
            description: "one second",
            value: Some("1".to_owned()),
            expected_seconds: Ok(Some(1)),
        },
        DeliverySecondsTestCase {
            description: "the longest interval",
            value: Some(RECALL_DELIVERY_MAX_SECONDS.to_string()),
            expected_seconds: Ok(Some(RECALL_DELIVERY_MAX_SECONDS)),
        },
        DeliverySecondsTestCase {
            description: "no interval",
            value: Some("0".to_owned()),
            expected_seconds: Err(refused.clone()),
        },
        DeliverySecondsTestCase {
            description: "past the longest interval",
            value: Some((RECALL_DELIVERY_MAX_SECONDS + 1).to_string()),
            expected_seconds: Err(refused.clone()),
        },
        DeliverySecondsTestCase {
            description: "not a number",
            value: Some("5m".to_owned()),
            expected_seconds: Err(refused.clone()),
        },
    ];
    for test_case in test_cases {
        assert_eq!(
            read_seconds(test_case.value),
            test_case.expected_seconds,
            "{}",
            test_case.description
        );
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
    let test_cases = [DeliveryTimerTestCase {
        description: "a pass that can't run, a target without Recall, a copy and an idle pass",
        location: ScriptedLocation {
            passes: VecDeque::from([
                Some(Err("the location interpreter did not start".to_owned())),
                None,
                Some(Ok(copied.clone())),
                Some(Ok(RecallDeliveryReport::default())),
            ]),
            reported: Vec::new(),
            said: std::sync::Mutex::default(),
        },
        expected_reported: vec![
            RecallDeliveryReport {
                error: Some("the location interpreter did not start".to_owned()),
                ..RecallDeliveryReport::default()
            },
            copied,
            RecallDeliveryReport::default(),
        ],
        expected_said: &[
            "Recall delivery stopped: the location interpreter did not start; 0 finished-run invocations wait for the next pass.\n",
            "Recall delivery copied 2 finished-run invocations to the target's store; 1 still missing.\n",
        ],
    }];
    for test_case in test_cases {
        let location = run_timer(test_case.location);
        assert_eq!(
            location.reported, test_case.expected_reported,
            "{}: reported",
            test_case.description
        );
        assert_eq!(
            *location.said.lock().expect("said"),
            test_case.expected_said,
            "{}: said",
            test_case.description
        );
    }
}
