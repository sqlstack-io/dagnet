use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use chrono::{DateTime, Utc};
use dagnet_server::recall_delivery::models::RecallDeliveryReport;
use dagnet_server::runs::models::RecallDeliveryRunsPage;
use serde_json::Value;
use uuid::Uuid;

use crate::store_test_types::Backend;

/// How the fake store answers one invocation's copy.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Copied {
    /// The invocation is copied with its own header.
    Own,
    /// The invocation is copied with a stand-in header.
    StandIn,
    /// The invocation still waits for its header.
    Waiting,
    /// The store refuses the copy.
    Refused,
}

/// A server that lists fixed pages and a store that holds a fixed set of invocations and gains each one it copies.
pub(crate) struct FakeDeliveryHost {
    pub(crate) pages: Vec<Result<RecallDeliveryRunsPage, String>>,
    pub(crate) copies: BTreeMap<String, Copied>,
    pub(crate) opens: Result<(), String>,
    pub(crate) reads: Result<(), String>,
    pub(crate) held: RefCell<BTreeSet<String>>,
    pub(crate) listings: RefCell<usize>,
    pub(crate) copied: RefCell<Vec<String>>,
    pub(crate) asked_since: RefCell<Vec<DateTime<Utc>>>,
    pub(crate) sinks: RefCell<(usize, usize)>,
}

/// A location whose passes answer in turn from a script, recording what it reports and says.
pub(crate) struct ScriptedLocation {
    pub(crate) passes: VecDeque<Option<Result<RecallDeliveryReport, String>>>,
    pub(crate) reported: Vec<RecallDeliveryReport>,
    pub(crate) said: std::sync::Mutex<Vec<String>>,
}

/// One delivery report a location sent `minutes_ago` minutes before the read.
pub(crate) struct SentReport {
    pub(crate) location_id: Uuid,
    pub(crate) target: &'static str,
    pub(crate) minutes_ago: i64,
    pub(crate) health: Value,
}

/// One delivery pass over a fake server and store, and what it should copy and report.
pub(crate) struct DeliveryPassTestCase {
    pub(crate) description: &'static str,
    pub(crate) host: FakeDeliveryHost,
    /// Where the store's retention begins, in hours before the listing.
    pub(crate) since_hours_ago: i64,
    /// Whether the pass starts after its copying deadline.
    pub(crate) deadline_passed: bool,
    pub(crate) expected_copied: &'static [&'static str],
    pub(crate) expected_delivered: u64,
    pub(crate) expected_incomplete: u64,
    pub(crate) expected_missing: u64,
    /// When the oldest missing invocation's run ended, in hours before the listing.
    pub(crate) expected_oldest_missing_hours_ago: Option<i64>,
    pub(crate) expected_error: Option<&'static str>,
    /// How many times the store opened and closed.
    pub(crate) expected_sinks: (usize, usize),
    pub(crate) expected_listings: usize,
}

/// One pass and the times it asks the store about, in hours before the listing.
pub(crate) struct DeliveryAskTestCase {
    pub(crate) description: &'static str,
    pub(crate) host: FakeDeliveryHost,
    pub(crate) expected_asked_hours_ago: &'static [i64],
}

/// A pass whose step fails with a long reason, and how many characters of it the report keeps.
pub(crate) struct DeliveryErrorTestCase {
    pub(crate) description: &'static str,
    pub(crate) host: FakeDeliveryHost,
    pub(crate) expected_error_characters: Option<usize>,
}

/// An interval a location's environment sets between delivery passes.
pub(crate) struct DeliverySecondsTestCase {
    pub(crate) description: &'static str,
    pub(crate) value: Option<String>,
    /// The interval taken, or `Err(true)` when the value is refused with a message naming the variable.
    pub(crate) expected_seconds: Result<Option<u64>, bool>,
}

/// Passes a location runs on a one-second timer, and what it reports and says.
pub(crate) struct DeliveryTimerTestCase {
    pub(crate) description: &'static str,
    pub(crate) location: ScriptedLocation,
    pub(crate) expected_reported: Vec<RecallDeliveryReport>,
    pub(crate) expected_said: &'static [&'static str],
}

/// What a listed backlog shows: its target, missing count, hours since its oldest waiting run ended, whether it is failing, its error and whether it is soon pruned.
pub(crate) type ShownBacklog = (
    &'static str,
    Option<u64>,
    Option<i64>,
    bool,
    Option<&'static str>,
    bool,
);

/// A backlog read over seeded reports of an active and an archived location.
pub(crate) struct RecallBacklogsTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_backlogs: &'static [ShownBacklog],
}

/// A lost-run read over seeded reports and expired runs ended 30 days and an hour ago.
pub(crate) struct LostRunsTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_lost: &'static [&'static str],
}

/// A losses read over recorded lost runs of an active and an archived location: each target, its count and the days since its newest lost run ended.
pub(crate) struct RecallLossesTestCase {
    pub(crate) description: &'static str,
    pub(crate) backend: Backend,
    pub(crate) expected_losses: &'static [(&'static str, u64, i64)],
}
