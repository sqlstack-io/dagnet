//! A person cancels one queued member of a running group: it ends cancelled before launch, a replay changes nothing, the other members carry on and the group ends cancelled naming them.

use crate::runs::groups_helpers::cancel_a_queued_member;
use crate::runs::test_types::{MemberCancelOutcome, MemberCancelRequestTestCase};
use crate::store_helpers::{close_test_store, open_test_store, run};
use crate::store_test_types::Backend;

#[test]
fn given_a_running_group_when_a_person_cancels_a_queued_member_then_it_ends_cancelled_naming_them_and_the_group_ends_cancelled()
 {
    let expected = || {
        MemberCancelOutcome {
        refusals: vec![
            "invalid control-plane data: member cancel needs a reason".into(),
            "invalid control-plane data: inventory_job is not a member of this job group run"
                .into(),
        ],
        applied: (true, false),
        cancelled: ("cancelled".into(), "cancelled before launch".into()),
        ended_refusal: "invalid control-plane data: marts_job already ended cancelled; only a queued or running member can be cancelled".into(),
        staging_carried_on: true,
        group: (
            "cancelled".into(),
            "marts_job cancelled by orders-admin: The orders feed is wrong".into(),
        ),
    }
    };
    let test_cases = [
        MemberCancelRequestTestCase {
            description: "SQLite",
            backend: Backend::Sqlite,
            expected_outcome: expected(),
        },
        MemberCancelRequestTestCase {
            description: "PostgreSQL",
            backend: Backend::Postgres,
            expected_outcome: expected(),
        },
    ];
    for test_case in test_cases {
        run(async {
            let Some(fixture) = open_test_store(test_case.backend).await else {
                return;
            };
            let outcome = cancel_a_queued_member(&fixture.store).await;
            assert_eq!(
                outcome, test_case.expected_outcome,
                "{}",
                test_case.description
            );
            close_test_store(fixture).await;
        });
    }
}
