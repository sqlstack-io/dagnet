//! A Recall delivery listing's rolling windows read every run in the store's retention once a day, and fall back to every run when the calendar cannot place them.

use crate::runs::recall_windows_helpers::{run_ends, unread_on_day};
use crate::runs::test_types::{RecallSliceCoverageTestCase, RecallWindowBoundsTestCase};
use chrono::{DateTime, TimeDelta, Utc};
use dagnet_server::runs::main::recall_delivery::listed_ranges::listed_ranges;

#[test]
fn given_a_day_of_listings_every_five_or_ten_minutes_when_their_slices_are_joined_then_every_run_in_the_stores_retention_is_read()
 {
    let test_cases = [
        RecallSliceCoverageTestCase {
            description: "a 7-day store, listed 100 s into each slice",
            retention_days: 7,
            pass_offset_seconds: 100,
            pass_interval_seconds: 300,
            run_step_seconds: 97,
            expected_unread: &[],
        },
        RecallSliceCoverageTestCase {
            description: "a 7-day store, listed every other slice",
            retention_days: 7,
            pass_offset_seconds: 100,
            pass_interval_seconds: 600,
            run_step_seconds: 97,
            expected_unread: &[],
        },
        RecallSliceCoverageTestCase {
            description: "a 1-day store, listed 250 s into each slice",
            retention_days: 1,
            pass_offset_seconds: 250,
            pass_interval_seconds: 300,
            run_step_seconds: 13,
            expected_unread: &[],
        },
        RecallSliceCoverageTestCase {
            description: "a 90-day store, listed as each slice starts",
            retention_days: 90,
            pass_offset_seconds: 0,
            pass_interval_seconds: 300,
            run_step_seconds: 997,
            expected_unread: &[],
        },
    ];
    let day: DateTime<Utc> = "2026-06-15T00:00:00Z".parse().expect("midnight");
    for test_case in test_cases {
        let unread: Vec<String> = unread_on_day(
            (
                day,
                TimeDelta::seconds(test_case.pass_offset_seconds),
                TimeDelta::seconds(test_case.pass_interval_seconds),
            ),
            TimeDelta::days(test_case.retention_days),
            &run_ends(day, test_case.retention_days, test_case.run_step_seconds),
        )
        .iter()
        .map(DateTime::to_rfc3339)
        .collect();
        assert_eq!(
            unread, test_case.expected_unread,
            "{}",
            test_case.description
        );
    }
}

#[test]
fn given_a_listing_that_names_a_time_at_the_calendars_edge_when_its_windows_are_placed_then_it_lists_every_run_since_instead_of_failing()
 {
    let noon: DateTime<Utc> = "2026-06-15T12:00:00Z".parse().expect("noon");
    let earliest = DateTime::<Utc>::MIN_UTC;
    let test_cases = [
        RecallWindowBoundsTestCase {
            description: "a location's retention that starts at the calendar's first instant",
            listed_at: noon,
            since: earliest,
            expected_ranges: vec![(earliest, None)],
        },
        RecallWindowBoundsTestCase {
            description: "a continued listing that names the calendar's first hour as its listing time",
            listed_at: earliest + TimeDelta::hours(1),
            since: earliest,
            expected_ranges: vec![(earliest, None)],
        },
    ];
    for test_case in test_cases {
        assert_eq!(
            listed_ranges(test_case.listed_at, test_case.since, Some(14)),
            test_case.expected_ranges,
            "{}",
            test_case.description
        );
    }
}
