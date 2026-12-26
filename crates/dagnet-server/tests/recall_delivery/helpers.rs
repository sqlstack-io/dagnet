use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, TimeDelta, Utc};
use dagnet_server::recall_delivery::models::RecallDeliveryReport;
use dagnet_server::recall_delivery::types::{RecallDeliveryHost, RecallDeliveryLocation};
use dagnet_server::runs::models::{
    RecallDeliveryInvocation, RecallDeliveryRunCursor, RecallDeliveryRunsPage,
};
use uuid::Uuid;

/// When the fake server lists, which the listed invocations' starts and run ends count from.
pub(crate) const LISTED_AT: &str = "2026-06-15T12:00:00Z";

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

impl FakeDeliveryHost {
    pub(crate) fn new(pages: Vec<Result<RecallDeliveryRunsPage, String>>) -> Self {
        Self {
            pages,
            copies: BTreeMap::new(),
            opens: Ok(()),
            reads: Ok(()),
            held: RefCell::default(),
            listings: RefCell::default(),
            copied: RefCell::default(),
            asked_since: RefCell::default(),
            sinks: RefCell::default(),
        }
    }
}

impl RecallDeliveryHost for FakeDeliveryHost {
    type Sink = ();

    fn list(
        &self,
        _since: DateTime<Utc>,
        _after: Option<RecallDeliveryRunCursor>,
    ) -> Result<RecallDeliveryRunsPage, String> {
        let index: usize = *self.listings.borrow();
        *self.listings.borrow_mut() += 1;
        self.pages
            .get(index)
            .cloned()
            .unwrap_or_else(|| Err(format!("listed past the last page, at {index}")))
    }

    fn open_sink(&self) -> Result<(), String> {
        self.opens.clone()?;
        self.sinks.borrow_mut().0 += 1;
        Ok(())
    }

    fn delivered(
        &self,
        _sink: &(),
        (ids, started_since): (&[String], DateTime<Utc>),
    ) -> Result<BTreeSet<String>, String> {
        self.reads.clone()?;
        self.asked_since.borrow_mut().push(started_since);
        let held = self.held.borrow();
        Ok(ids
            .iter()
            .filter(|id| held.contains(*id))
            .cloned()
            .collect())
    }

    fn copy_invocation(
        &self,
        _sink: &(),
        invocation: &RecallDeliveryInvocation,
    ) -> Result<Option<bool>, String> {
        let copied: Copied = self
            .copies
            .get(&invocation.invocation_id)
            .copied()
            .unwrap_or(Copied::Own);
        let own: Option<bool> = match copied {
            Copied::Own => Some(true),
            Copied::StandIn => Some(false),
            Copied::Waiting => None,
            Copied::Refused => return Err(format!("refused {}", invocation.invocation_id)),
        };
        self.copied
            .borrow_mut()
            .push(invocation.invocation_id.clone());
        if own.is_some() {
            self.held
                .borrow_mut()
                .insert(invocation.invocation_id.clone());
        }
        Ok(own)
    }

    fn close_sink(&self, _sink: ()) {
        self.sinks.borrow_mut().1 += 1;
    }
}

/// A listed invocation of a run that started `started_hours_ago` and ended `ended_hours_ago` before the listing.
pub(crate) fn invocation(
    id: &str,
    (started_hours_ago, ended_hours_ago): (i64, i64),
) -> RecallDeliveryInvocation {
    let listed_at: DateTime<Utc> = LISTED_AT.parse().expect("listing time");
    RecallDeliveryInvocation {
        invocation_id: id.to_owned(),
        invocation_started_at: (listed_at - TimeDelta::hours(started_hours_ago)).to_rfc3339(),
        run_id: Uuid::new_v5(&Uuid::NAMESPACE_OID, id.as_bytes()),
        run_ended_at: listed_at - TimeDelta::hours(ended_hours_ago),
    }
}

/// A page of these invocations, the last when `more` is false.
pub(crate) fn page(
    invocations: Vec<RecallDeliveryInvocation>,
    more: bool,
) -> Result<RecallDeliveryRunsPage, String> {
    let listed_at: DateTime<Utc> = LISTED_AT.parse().expect("listing time");
    let next = more.then(|| {
        let last = invocations.last().expect("a continued page lists a run");
        RecallDeliveryRunCursor {
            ended_at: last.run_ended_at,
            run_id: last.run_id,
            listed_at,
        }
    });
    Ok(RecallDeliveryRunsPage {
        invocations,
        next,
        run_log_days: Some(30),
    })
}

/// When the run of the invocation listed `hours_ago` before the listing ended.
pub(crate) fn hours_ago(hours: i64) -> DateTime<Utc> {
    LISTED_AT.parse::<DateTime<Utc>>().expect("listing time") - TimeDelta::hours(hours)
}

/// A location whose passes answer in turn from a script, recording what it reports and says.
pub(crate) struct ScriptedLocation {
    pub(crate) passes: std::collections::VecDeque<Option<Result<RecallDeliveryReport, String>>>,
    pub(crate) reported: Vec<RecallDeliveryReport>,
    pub(crate) said: std::sync::Mutex<Vec<String>>,
}

impl RecallDeliveryLocation for ScriptedLocation {
    async fn pass(&mut self) -> Option<Result<RecallDeliveryReport, String>> {
        self.passes.pop_front().flatten()
    }

    async fn report(&mut self, report: RecallDeliveryReport) {
        self.reported.push(report);
    }

    fn say(&self, line: &str) {
        self.said.lock().expect("said").push(line.to_owned());
    }
}
