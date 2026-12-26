//! A delivery pass copies what the target's store lacks, oldest run first, and reports what it copied and what is still missing, whichever step fails.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use dagnet_server::recall_delivery::constants::RECALL_DELIVERY_ERROR_CHARACTERS;
use dagnet_server::recall_delivery::main::deliver_recall::deliver_recall;
use dagnet_server::recall_delivery::models::RecallDeliveryReport;

use crate::recall_delivery::helpers::{Copied, FakeDeliveryHost, hours_ago, invocation, page};
use crate::recall_delivery::test_types::DeliveryPassTestCase;

fn with(mut host: FakeDeliveryHost, held: &[&str], copies: &[(&str, Copied)]) -> FakeDeliveryHost {
    host.held = std::cell::RefCell::new(held.iter().map(|id| (*id).to_owned()).collect());
    host.copies = copies
        .iter()
        .map(|(id, copied)| ((*id).to_owned(), *copied))
        .collect::<BTreeMap<_, _>>();
    host
}

#[test]
fn given_a_listing_and_a_store_when_a_pass_runs_then_it_copies_what_the_store_lacks_and_reports_what_is_missing()
 {
    let test_cases = [
        DeliveryPassTestCase {
            description: "copies only what the store lacks, oldest run first",
            host: with(
                FakeDeliveryHost::new(vec![page(
                    vec![
                        invocation("a", (10, 9)),
                        invocation("b", (8, 7)),
                        invocation("c", (6, 5)),
                    ],
                    false,
                )]),
                &["a"],
                &[],
            ),
            since_hours_ago: 48,
            deadline_passed: false,
            expected_copied: &["b", "c"],
            expected_delivered: 2,
            expected_incomplete: 0,
            expected_missing: 0,
            expected_oldest_missing_hours_ago: None,
            expected_error: None,
            expected_sinks: (1, 1),
            expected_listings: 1,
        },
        DeliveryPassTestCase {
            description: "a copy with a stand-in header counts as incomplete",
            host: with(
                FakeDeliveryHost::new(vec![page(vec![invocation("a", (6, 5))], false)]),
                &[],
                &[("a", Copied::StandIn)],
            ),
            since_hours_ago: 48,
            deadline_passed: false,
            expected_copied: &["a"],
            expected_delivered: 1,
            expected_incomplete: 1,
            expected_missing: 0,
            expected_oldest_missing_hours_ago: None,
            expected_error: None,
            expected_sinks: (1, 1),
            expected_listings: 1,
        },
        DeliveryPassTestCase {
            description: "an invocation waiting for its header is not delivered and stays missing",
            host: with(
                FakeDeliveryHost::new(vec![page(
                    vec![invocation("a", (6, 5)), invocation("b", (4, 3))],
                    false,
                )]),
                &[],
                &[("a", Copied::Waiting)],
            ),
            since_hours_ago: 48,
            deadline_passed: false,
            expected_copied: &["a", "b"],
            expected_delivered: 1,
            expected_incomplete: 0,
            expected_missing: 1,
            expected_oldest_missing_hours_ago: Some(5),
            expected_error: None,
            expected_sinks: (1, 1),
            expected_listings: 1,
        },
        DeliveryPassTestCase {
            description: "every page is copied, through one store connection",
            host: FakeDeliveryHost::new(vec![
                page(vec![invocation("a", (10, 9))], true),
                page(vec![invocation("b", (8, 7))], false),
            ]),
            since_hours_ago: 48,
            deadline_passed: false,
            expected_copied: &["a", "b"],
            expected_delivered: 2,
            expected_incomplete: 0,
            expected_missing: 0,
            expected_oldest_missing_hours_ago: None,
            expected_error: None,
            expected_sinks: (1, 1),
            expected_listings: 2,
        },
        DeliveryPassTestCase {
            description: "a listing of nothing never opens the store",
            host: FakeDeliveryHost::new(vec![page(Vec::new(), false)]),
            since_hours_ago: 48,
            deadline_passed: false,
            expected_copied: &[],
            expected_delivered: 0,
            expected_incomplete: 0,
            expected_missing: 0,
            expected_oldest_missing_hours_ago: None,
            expected_error: None,
            expected_sinks: (0, 0),
            expected_listings: 1,
        },
        DeliveryPassTestCase {
            description: "a run that started before the store's retention is neither copied nor missing",
            host: FakeDeliveryHost::new(vec![page(
                vec![invocation("old", (30, 29)), invocation("b", (8, 7))],
                false,
            )]),
            since_hours_ago: 24,
            deadline_passed: false,
            expected_copied: &["b"],
            expected_delivered: 1,
            expected_incomplete: 0,
            expected_missing: 0,
            expected_oldest_missing_hours_ago: None,
            expected_error: None,
            expected_sinks: (1, 1),
            expected_listings: 1,
        },
        DeliveryPassTestCase {
            description: "a store that can't be read counts its whole page missing",
            host: FakeDeliveryHost {
                reads: Err("the store did not answer".to_owned()),
                ..FakeDeliveryHost::new(vec![page(
                    vec![invocation("a", (10, 9)), invocation("b", (8, 7))],
                    false,
                )])
            },
            since_hours_ago: 48,
            deadline_passed: false,
            expected_copied: &[],
            expected_delivered: 0,
            expected_incomplete: 0,
            expected_missing: 2,
            expected_oldest_missing_hours_ago: Some(9),
            expected_error: Some("the store did not answer"),
            expected_sinks: (1, 1),
            expected_listings: 1,
        },
        DeliveryPassTestCase {
            description: "a store that won't open counts the page missing and has nothing to close",
            host: FakeDeliveryHost {
                opens: Err("no store".to_owned()),
                ..FakeDeliveryHost::new(vec![page(vec![invocation("a", (6, 5))], false)])
            },
            since_hours_ago: 48,
            deadline_passed: false,
            expected_copied: &[],
            expected_delivered: 0,
            expected_incomplete: 0,
            expected_missing: 1,
            expected_oldest_missing_hours_ago: Some(5),
            expected_error: Some("no store"),
            expected_sinks: (0, 0),
            expected_listings: 1,
        },
        DeliveryPassTestCase {
            description: "a refused copy ends the pass, which still counts what its page lacks",
            host: with(
                FakeDeliveryHost::new(vec![
                    page(
                        vec![
                            invocation("a", (10, 9)),
                            invocation("b", (8, 7)),
                            invocation("c", (6, 5)),
                        ],
                        true,
                    ),
                    page(vec![invocation("d", (4, 3))], false),
                ]),
                &[],
                &[("b", Copied::Refused)],
            ),
            since_hours_ago: 48,
            deadline_passed: false,
            expected_copied: &["a"],
            expected_delivered: 1,
            expected_incomplete: 0,
            expected_missing: 2,
            expected_oldest_missing_hours_ago: Some(7),
            expected_error: Some("refused b"),
            expected_sinks: (1, 1),
            expected_listings: 1,
        },
        DeliveryPassTestCase {
            description: "a listing that fails keeps what earlier pages counted",
            host: with(
                FakeDeliveryHost::new(vec![
                    page(vec![invocation("a", (10, 9))], true),
                    Err("the server did not answer".to_owned()),
                ]),
                &[],
                &[("a", Copied::Waiting)],
            ),
            since_hours_ago: 48,
            deadline_passed: false,
            expected_copied: &["a"],
            expected_delivered: 0,
            expected_incomplete: 0,
            expected_missing: 1,
            expected_oldest_missing_hours_ago: Some(9),
            expected_error: Some("the server did not answer"),
            expected_sinks: (1, 1),
            expected_listings: 2,
        },
        DeliveryPassTestCase {
            description: "past its deadline a pass copies nothing and counts every listed run missing",
            host: FakeDeliveryHost::new(vec![
                page(vec![invocation("a", (6, 5))], true),
                page(vec![invocation("b", (4, 3))], false),
            ]),
            since_hours_ago: 48,
            deadline_passed: true,
            expected_copied: &[],
            expected_delivered: 0,
            expected_incomplete: 0,
            expected_missing: 2,
            expected_oldest_missing_hours_ago: Some(5),
            expected_error: None,
            expected_sinks: (1, 1),
            expected_listings: 2,
        },
    ];
    for test_case in test_cases {
        let deadline: Instant = if test_case.deadline_passed {
            Instant::now()
        } else {
            Instant::now() + Duration::from_secs(60)
        };
        let since = hours_ago(test_case.since_hours_ago);
        let report: RecallDeliveryReport = deliver_recall(&test_case.host, since, deadline);
        let copied: Vec<String> = test_case.host.copied.borrow().clone();
        assert_eq!(
            copied, test_case.expected_copied,
            "{}: copied",
            test_case.description
        );
        assert_eq!(
            report,
            RecallDeliveryReport {
                missing: test_case.expected_missing,
                run_log_days: Some(30),
                since: Some(since),
                oldest_missing_at: test_case.expected_oldest_missing_hours_ago.map(hours_ago),
                delivered: test_case.expected_delivered,
                incomplete: test_case.expected_incomplete,
                error: test_case.expected_error.map(str::to_owned),
            },
            "{}: report",
            test_case.description
        );
        assert_eq!(
            *test_case.host.sinks.borrow(),
            test_case.expected_sinks,
            "{}: store opened and closed",
            test_case.description
        );
        assert_eq!(
            *test_case.host.listings.borrow(),
            test_case.expected_listings,
            "{}: listings",
            test_case.description
        );
    }
}

#[test]
fn given_a_page_of_runs_when_a_pass_asks_the_store_what_it_holds_then_it_asks_from_the_pages_earliest_start()
 {
    let host = FakeDeliveryHost::new(vec![page(
        vec![invocation("a", (8, 7)), invocation("b", (10, 3))],
        false,
    )]);
    let report = deliver_recall(
        &host,
        hours_ago(48),
        Instant::now() + Duration::from_secs(60),
    );
    assert_eq!(report.delivered, 2);
    let asked: BTreeSet<_> = host.asked_since.borrow().iter().copied().collect();
    assert_eq!(asked, BTreeSet::from([hours_ago(10)]));
}

#[test]
fn given_a_long_failure_when_a_pass_reports_it_then_the_report_keeps_a_bounded_prefix() {
    let host = FakeDeliveryHost {
        reads: Err("x".repeat(RECALL_DELIVERY_ERROR_CHARACTERS * 3)),
        ..FakeDeliveryHost::new(vec![page(vec![invocation("a", (6, 5))], false)])
    };
    let report = deliver_recall(
        &host,
        hours_ago(48),
        Instant::now() + Duration::from_secs(60),
    );
    assert_eq!(
        report.error.map(|error| error.chars().count()),
        Some(RECALL_DELIVERY_ERROR_CHARACTERS)
    );
}
