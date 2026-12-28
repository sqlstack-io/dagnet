use uuid::Uuid;

use crate::task_process::types::OutboxChange;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Note {
    pub(super) id: Uuid,
    pub(super) text: &'static str,
}

impl OutboxChange for Note {
    fn event_id(&self) -> Uuid {
        self.id
    }

    fn content(&self) -> String {
        self.text.into()
    }
}

pub(super) struct OutboxAdmissionTestCase {
    pub(super) description: &'static str,
    pub(super) second: Note,
    pub(super) expected_conflict: bool,
    pub(super) expected_queued: Vec<Note>,
}

pub(super) struct SendChangesTestCase {
    pub(super) description: &'static str,
    pub(super) first_answer: Option<u16>,
    pub(super) expected_posts: usize,
    pub(super) expected_failure: Option<&'static str>,
    pub(super) expected_refusal: bool,
}

pub(super) struct RetryTestCase {
    pub(super) description: &'static str,
    pub(super) status: reqwest::StatusCode,
    pub(super) lost: bool,
    pub(super) grace_seconds: u64,
    pub(super) expected_attempts: usize,
    pub(super) expected_outage: bool,
}
