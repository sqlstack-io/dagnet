use std::convert::Infallible;

use uuid::Uuid;

use crate::task_process::errors::OutboxError;
use crate::task_process::models::Outbox;
use crate::task_process::tests::test_types::{Note, OutboxAdmissionTestCase};

#[test]
fn given_an_event_id_already_queued_when_queueing_again_then_one_content_per_id_is_sent() {
    let first = Note {
        id: Uuid::now_v7(),
        text: "warn",
    };
    let other = Note {
        id: Uuid::now_v7(),
        text: "success",
    };
    let test_cases = [
        OutboxAdmissionTestCase {
            description: "same content under the same ID is a retry",
            second: first.clone(),
            expected_conflict: false,
            expected_queued: vec![first.clone()],
        },
        OutboxAdmissionTestCase {
            description: "different content under the same ID keeps the original",
            second: Note {
                id: first.id,
                text: other.text,
            },
            expected_conflict: true,
            expected_queued: vec![first.clone()],
        },
        OutboxAdmissionTestCase {
            description: "another ID queues a second change",
            second: other.clone(),
            expected_conflict: false,
            expected_queued: vec![first.clone(), other],
        },
    ];
    for test_case in test_cases {
        let outbox =
            Outbox::open(|_| Ok::<_, Infallible>(std::thread::spawn(|| ()))).expect("outbox");
        outbox.push(first.clone()).expect("first change");
        let result = outbox.push(test_case.second);
        let conflict = matches!(result, Err(OutboxError::ConflictingChange {event_id, position: 1, ..}) if event_id == first.id);
        assert!(result.is_ok() || conflict, "unexpected result: {result:?}");
        assert_eq!(
            (conflict, outbox.queued()),
            (test_case.expected_conflict, test_case.expected_queued),
            "{}",
            test_case.description
        );
    }
}
