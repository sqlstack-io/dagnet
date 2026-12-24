//! A group member's `not_before` holds it until a time of day, and a member that excludes an upstream member from its waits starts however that member ends, and records how it stood.

use crate::runs::groups_helpers::{
    member_not_waiting_for_one, members_after_upstream, members_before_their_time,
};
use crate::runs::test_types::{NotBeforeTestCase, NotBeforeUpstreamTestCase, NotWaitedForTestCase};
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;
use dagnet_server::group_outcomes::models::NotWaitedFor;
use dagnet_server::groups::models::RunStatus;
use dagnet_server::runs::models::{NodeOutcome, RunOrigin, RunOutcome};

#[test]
fn given_a_member_that_excludes_an_upstream_member_when_it_starts_then_it_records_that_member_for_readers_of_the_location()
 {
    let test_cases = [
        NotWaitedForTestCase {
            description: "SQLite: orders_job starts after staging_job, however products_job ends",
            backend: Backend::Sqlite,
            expected_first: vec!["products_job", "staging_job"],
            expected_not_waited_for: ("products_job", RunStatus::Failed),
        },
        NotWaitedForTestCase {
            description: "PostgreSQL: orders_job starts after staging_job, however products_job ends",
            backend: Backend::Postgres,
            expected_first: vec!["products_job", "staging_job"],
            expected_not_waited_for: ("products_job", RunStatus::Failed),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let (first, waited, recorded, products) =
                member_not_waiting_for_one(&fixture.store).await;
            assert_eq!(
                (
                    first.iter().map(String::as_str).collect::<Vec<_>>(),
                    waited,
                    recorded
                ),
                (
                    test_case.expected_first,
                    true,
                    vec![NotWaitedFor {
                        job_key: test_case.expected_not_waited_for.0.into(),
                        run_id: Some(products),
                        status: Some(test_case.expected_not_waited_for.1),
                    }]
                ),
                "{}: orders_job waits for staging_job only, and records how products_job stood when it started",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_member_with_not_before_when_the_scheduler_claims_then_it_waits_for_that_time_only_in_runs_no_person_started()
 {
    let test_cases = [
        NotBeforeTestCase {
            description: "SQLite: a scheduled run waits for a time still ahead",
            backend: Backend::Sqlite,
            origin: RunOrigin::Schedule,
            due_minutes_ago: 30,
            not_before_minutes_from_now: 30,
            expected_claimed: vec!["inventory_job"],
            expected_due_in_hours: Some((0, 1)),
        },
        NotBeforeTestCase {
            description: "SQLite: a scheduled run starts the member once the time has passed",
            backend: Backend::Sqlite,
            origin: RunOrigin::Schedule,
            due_minutes_ago: 90,
            not_before_minutes_from_now: -30,
            expected_claimed: vec!["inventory_job", "staging_job"],
            expected_due_in_hours: None,
        },
        NotBeforeTestCase {
            description: "SQLite: a time of day earlier than the run's due time means the next day",
            backend: Backend::Sqlite,
            origin: RunOrigin::Schedule,
            due_minutes_ago: 30,
            not_before_minutes_from_now: -60,
            expected_claimed: vec!["inventory_job"],
            expected_due_in_hours: Some((22, 24)),
        },
        NotBeforeTestCase {
            description: "SQLite: a sensor's run waits too",
            backend: Backend::Sqlite,
            origin: RunOrigin::Sensor,
            due_minutes_ago: 30,
            not_before_minutes_from_now: 30,
            expected_claimed: vec!["inventory_job"],
            expected_due_in_hours: Some((0, 1)),
        },
        NotBeforeTestCase {
            description: "SQLite: a run a person started doesn't wait",
            backend: Backend::Sqlite,
            origin: RunOrigin::Manual,
            due_minutes_ago: 30,
            not_before_minutes_from_now: 30,
            expected_claimed: vec!["inventory_job", "staging_job"],
            expected_due_in_hours: None,
        },
        NotBeforeTestCase {
            description: "PostgreSQL: a scheduled run waits for a time still ahead",
            backend: Backend::Postgres,
            origin: RunOrigin::Schedule,
            due_minutes_ago: 30,
            not_before_minutes_from_now: 30,
            expected_claimed: vec!["inventory_job"],
            expected_due_in_hours: Some((0, 1)),
        },
        NotBeforeTestCase {
            description: "PostgreSQL: a time of day earlier than the run's due time means the next day",
            backend: Backend::Postgres,
            origin: RunOrigin::Schedule,
            due_minutes_ago: 30,
            not_before_minutes_from_now: -60,
            expected_claimed: vec!["inventory_job"],
            expected_due_in_hours: Some((22, 24)),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let time = (chrono::Utc::now()
                + chrono::TimeDelta::minutes(test_case.not_before_minutes_from_now))
            .format("%H:%M")
            .to_string();
            let (claimed, waits) = members_before_their_time(
                &fixture.store,
                &time,
                (test_case.origin, test_case.due_minutes_ago),
            )
            .await;
            assert_eq!(
                claimed, test_case.expected_claimed,
                "{}: inventory_job waits for nothing, marts_job for staging_job",
                test_case.description
            );
            assert_eq!(
                waits
                    .iter()
                    .map(|(time, timezone, _)| (time.as_str(), timezone.as_str()))
                    .collect::<Vec<_>>(),
                test_case
                    .expected_due_in_hours
                    .map(|_| (time.as_str(), "UTC"))
                    .into_iter()
                    .collect::<Vec<_>>(),
                "{}: a waiting member shows the time and zone it waits for",
                test_case.description
            );
            let due_in: Vec<bool> = waits
                .iter()
                .zip(test_case.expected_due_in_hours)
                .map(|((_, _, minutes), (from, to))| (from * 60..=to * 60).contains(minutes))
                .collect();
            assert_eq!(
                due_in,
                vec![true; usize::from(test_case.expected_due_in_hours.is_some())],
                "{}: due within {:?} hours, waits {waits:?}",
                test_case.description,
                test_case.expected_due_in_hours
            );
            close_test_store(fixture).await;
        });
    }
}

#[test]
fn given_a_member_with_not_before_when_the_member_it_runs_after_fails_then_its_on_failure_applies_at_once()
 {
    let test_cases = [
        NotBeforeUpstreamTestCase {
            description: "SQLite: after a failed upstream, marts_job, under on_failure = run, starts before its time beside inventory_job",
            backend: Backend::Sqlite,
            staging: (NodeOutcome::Failed, RunOutcome::Failed),
            expected_claimed: vec!["inventory_job", "marts_job"],
        },
        NotBeforeUpstreamTestCase {
            description: "SQLite: after a successful upstream, marts_job waits for its time",
            backend: Backend::Sqlite,
            staging: (NodeOutcome::Success, RunOutcome::Success),
            expected_claimed: vec!["inventory_job"],
        },
        NotBeforeUpstreamTestCase {
            description: "PostgreSQL: after a failed upstream, marts_job, under on_failure = run, starts before its time beside inventory_job",
            backend: Backend::Postgres,
            staging: (NodeOutcome::Failed, RunOutcome::Failed),
            expected_claimed: vec!["inventory_job", "marts_job"],
        },
        NotBeforeUpstreamTestCase {
            description: "PostgreSQL: after a successful upstream, marts_job waits for its time",
            backend: Backend::Postgres,
            staging: (NodeOutcome::Success, RunOutcome::Success),
            expected_claimed: vec!["inventory_job"],
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let claimed = members_after_upstream(&fixture.store, test_case.staging).await;
            assert_eq!(
                claimed, test_case.expected_claimed,
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
