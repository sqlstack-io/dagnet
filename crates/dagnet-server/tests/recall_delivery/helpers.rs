use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use chrono::{DateTime, TimeDelta, Utc};
use dagnet_server::recall_delivery::main::deliver_recall::deliver_recall;
use dagnet_server::recall_delivery::main::lost_runs::lost_runs;
use dagnet_server::recall_delivery::main::recall_backlogs::recall_backlogs;
use dagnet_server::recall_delivery::main::recall_delivery_seconds::recall_delivery_seconds;
use dagnet_server::recall_delivery::main::recall_losses::recall_losses;
use dagnet_server::recall_delivery::main::run_recall_deliveries::run_recall_deliveries;
use dagnet_server::recall_delivery::models::{ExpiredRun, RecallDeliveryReport};
use dagnet_server::recall_delivery::types::{RecallDeliveryHost, RecallDeliveryLocation};
use dagnet_server::runs::models::{
    RecallDeliveryInvocation, RecallDeliveryRunCursor, RecallDeliveryRunsPage,
};
use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::recall_delivery::test_types::{
    Copied, FakeDeliveryHost, ScriptedLocation, SentReport, ShownBacklog,
};

/// When the fake server lists, which the listed invocations' starts and run ends count from.
const LISTED_AT: &str = "2026-06-15T12:00:00Z";
/// The interval variable a location's environment sets.
pub(crate) const SECONDS_VARIABLE: &str = "DELIVERY_SECONDS";

impl FakeDeliveryHost {
    /// A server listing `pages` and a store that holds nothing yet, opens and reads.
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

/// `host` with its store already holding `held` and answering the copies of `copies` as given.
pub(crate) fn scripted_host(
    mut host: FakeDeliveryHost,
    held: &[&str],
    copies: &[(&str, Copied)],
) -> FakeDeliveryHost {
    host.held = RefCell::new(held.iter().map(|id| (*id).to_owned()).collect());
    host.copies = copies
        .iter()
        .map(|(id, copied)| ((*id).to_owned(), *copied))
        .collect();
    host
}

/// A listed invocation of a run that started `started_hours_ago` and ended `ended_hours_ago` before the listing.
pub(crate) fn invocation(
    id: &str,
    (started_hours_ago, ended_hours_ago): (i64, i64),
) -> RecallDeliveryInvocation {
    RecallDeliveryInvocation {
        invocation_id: id.to_owned(),
        invocation_started_at: hours_ago(started_hours_ago).to_rfc3339(),
        run_id: Uuid::new_v5(&Uuid::NAMESPACE_OID, id.as_bytes()),
        run_ended_at: hours_ago(ended_hours_ago),
    }
}

/// A page of these invocations, the last when `more` is false.
pub(crate) fn page(
    invocations: Vec<RecallDeliveryInvocation>,
    more: bool,
) -> Result<RecallDeliveryRunsPage, String> {
    let next = more.then(|| {
        let last = invocations.last().expect("a continued page lists a run");
        RecallDeliveryRunCursor {
            ended_at: last.run_ended_at,
            run_id: last.run_id,
            listed_at: hours_ago(0),
        }
    });
    Ok(RecallDeliveryRunsPage {
        invocations,
        next,
        run_log_days: Some(30),
    })
}

/// The time `hours` hours before the listing.
pub(crate) fn hours_ago(hours: i64) -> DateTime<Utc> {
    LISTED_AT.parse::<DateTime<Utc>>().expect("listing time") - TimeDelta::hours(hours)
}

/// One pass over `host` from `since_hours_ago`, already past its deadline when `deadline_passed`.
pub(crate) fn run_pass(
    host: &FakeDeliveryHost,
    since_hours_ago: i64,
    deadline_passed: bool,
) -> RecallDeliveryReport {
    let deadline: Instant = Instant::now() + Duration::from_secs(u64::from(!deadline_passed) * 60);
    deliver_recall(host, hours_ago(since_hours_ago), deadline)
}

/// The interval `value` sets, or, when it is refused, whether the refusal names the variable.
pub(crate) fn read_seconds(value: Option<String>) -> Result<Option<u64>, bool> {
    recall_delivery_seconds(
        SECONDS_VARIABLE,
        value.ok_or(std::env::VarError::NotPresent),
    )
    .map_err(|error| error.to_string().contains(SECONDS_VARIABLE))
}

/// `location` after six seconds of passes every second.
pub(crate) fn run_timer(mut location: ScriptedLocation) -> ScriptedLocation {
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
    location
}

/// A location named `name`, archived when `archived`.
pub(crate) async fn add_location(store: &ControlStore, (name, archived): (&str, bool)) -> Uuid {
    let location_id = Uuid::now_v7();
    let now: DateTime<Utc> = Utc::now();
    let transaction = begin(store, TransactionMode::Write).await.expect("begin");
    let (transaction, _) = query(
        transaction,
        "INSERT INTO {prefix}locations (location_id, name, created_by, created_at, archived_at) \
         VALUES ($1, $2, 'tester', $3, $4)",
        vec![
            Parameter::Id(location_id),
            Parameter::Text(name.to_owned()),
            Parameter::Time(now),
            Parameter::OptionalTime(archived.then_some(now)),
        ],
    )
    .await
    .expect("location");
    commit(transaction).await.expect("commit");
    location_id
}

/// Store each report as the location health event its location sent, in the order given.
pub(crate) async fn send_reports(store: &ControlStore, reports: &[SentReport]) {
    let now: DateTime<Utc> = Utc::now();
    let mut transaction = begin(store, TransactionMode::Write).await.expect("begin");
    for report in reports {
        let occurred_at = now - TimeDelta::minutes(report.minutes_ago);
        let payload = json!({
            "location_id": report.location_id,
            "report": {"target": report.target, "health": report.health},
        });
        (transaction, _) = query(
            transaction,
            "INSERT INTO {prefix}lifecycle_event_log (event_id, schema_version, producer, event_type, \
             occurred_at, received_at, invocation_id, payload_json, content_digest) \
             VALUES ($1, 1, 'location', 'location_health', $2, $2, $3, $4, 'x')",
            vec![
                Parameter::Text(Uuid::now_v7().to_string()),
                Parameter::Time(occurred_at),
                Parameter::Text(format!(
                    "location/{}/{}",
                    report.location_id,
                    occurred_at.date_naive()
                )),
                Parameter::Text(payload.to_string()),
            ],
        )
        .await
        .expect("report");
    }
    commit(transaction).await.expect("commit");
}

/// A delivery report that counted `missing` invocations, the oldest of whose runs ended at `oldest`, with `error` when the pass stopped.
pub(crate) fn delivery(missing: u64, oldest: Option<DateTime<Utc>>, error: Option<&str>) -> Value {
    json!({
        "kind": "recall_delivery",
        "missing": missing,
        "delivered": 0,
        "oldest_missing_at": oldest,
        "error": error,
    })
}

/// Store the platform event that retention lost a run of `target` that ended at `ended_at`.
pub(crate) async fn record_lost(
    store: &ControlStore,
    (location_id, target): (Uuid, &str),
    ended_at: DateTime<Utc>,
) {
    let payload = json!({"platform": {
        "kind": "recall_run_lost",
        "location_id": location_id,
        "target": target,
        "run_id": Uuid::now_v7(),
        "job_key": "orders",
        "ended_at": ended_at,
    }});
    let transaction = begin(store, TransactionMode::Write).await.expect("begin");
    let (transaction, _) = query(
        transaction,
        "INSERT INTO {prefix}lifecycle_event_log (event_id, schema_version, producer, event_type, \
         occurred_at, received_at, invocation_id, payload_json, content_digest) \
         VALUES ($1, 1, 'platform', 'platform_recall_run_lost', $2, $2, 'platform', $3, 'x')",
        vec![
            Parameter::Text(Uuid::now_v7().to_string()),
            Parameter::Time(Utc::now()),
            Parameter::Text(payload.to_string()),
        ],
    )
    .await
    .expect("lost run");
    commit(transaction).await.expect("commit");
}

/// Now, to the whole second, so times stored and read back compare equal.
fn whole_second_now() -> DateTime<Utc> {
    DateTime::from_timestamp(Utc::now().timestamp(), 0).expect("whole second")
}

/// The backlogs read over the reports of an active location `east` and an archived `west`, each shown with hours since its oldest waiting run ended; each listed backlog is pruned 30 days after that run ended.
pub(crate) async fn seeded_backlogs(store: &ControlStore) -> Vec<ShownBacklog> {
    let east = add_location(store, ("east", false)).await;
    let west = add_location(store, ("west", true)).await;
    let base: DateTime<Utc> = whole_second_now();
    let hours = |hours: i64| Some(base - TimeDelta::hours(hours));
    let report = |location_id, target, minutes_ago, health| SentReport {
        location_id,
        target,
        minutes_ago,
        health,
    };
    send_reports(
        store,
        &[
            report(east, "dev", 5, delivery(3, hours(2), None)),
            report(east, "prod", 5, delivery(1, hours(20 * 24), None)),
            report(
                east,
                "qa",
                5,
                delivery(3, Some(base - TimeDelta::minutes(10)), None),
            ),
            report(east, "ops", 180, delivery(0, None, None)),
            report(
                east,
                "ops",
                5,
                delivery(0, None, Some("the store did not answer")),
            ),
            report(east, "new", 30, delivery(0, None, Some("no store"))),
            report(east, "new", 5, delivery(0, None, Some("no store"))),
            report(east, "half", 5, delivery(4, hours(3), Some("refused"))),
            report(east, "fixed", 120, delivery(2, hours(5), None)),
            report(east, "fixed", 5, delivery(0, None, None)),
            report(east, "stale", 25 * 60, delivery(2, hours(30), None)),
            report(west, "dev", 5, delivery(3, hours(2), None)),
        ],
    )
    .await;
    let kept = TimeDelta::days(30);
    let transaction = begin(store, TransactionMode::Read).await.expect("begin");
    let (transaction, backlogs) = recall_backlogs(transaction, kept).await.expect("backlogs");
    commit(transaction).await.expect("commit");
    backlogs
        .into_iter()
        .map(|backlog| {
            assert_eq!(backlog.location_name, "east");
            assert_eq!(
                backlog.prunes_at,
                backlog.oldest_missing_at.map(|oldest| oldest + kept)
            );
            let target: &'static str =
                ["dev", "prod", "qa", "ops", "new", "half", "fixed", "stale"]
                    .into_iter()
                    .find(|target| *target == backlog.target)
                    .expect("a seeded target");
            let error: Option<&'static str> = ["the store did not answer", "no store", "refused"]
                .into_iter()
                .find(|error| backlog.error.as_deref() == Some(*error));
            (
                target,
                backlog.missing,
                backlog
                    .oldest_missing_at
                    .map(|oldest| (base - oldest).num_hours()),
                backlog.failing_since.is_some(),
                error,
                backlog.prune_soon,
            )
        })
        .collect()
}

/// The targets whose expired run, which ended 30 days and an hour ago, the seeded reports leave lost: `held` by its latest successful report, `none` with no report, `behind` whose latest report counted an older missing run, and `recent` held by a report made while the run was recent.
pub(crate) async fn seeded_lost_runs(store: &ControlStore) -> Vec<String> {
    let east = add_location(store, ("east", false)).await;
    let kept = TimeDelta::days(30);
    let ended_at: DateTime<Utc> = Utc::now() - kept - TimeDelta::hours(1);
    let listed = |missing, oldest: Option<DateTime<Utc>>, error: Option<&str>| {
        let mut health = delivery(missing, oldest, error);
        health["run_log_days"] = json!(30);
        health
    };
    let report = |target, minutes_ago, health| SentReport {
        location_id: east,
        target,
        minutes_ago,
        health,
    };
    let older = Some(ended_at - TimeDelta::hours(1));
    send_reports(
        store,
        &[
            report("held", 5, listed(0, None, None)),
            report("behind", 5, listed(1, older, None)),
            report(
                "recent",
                (kept + TimeDelta::hours(1)).num_minutes() - 30,
                listed(0, None, None),
            ),
            report(
                "recent",
                5,
                listed(1, older, Some("the store did not answer")),
            ),
        ],
    )
    .await;
    let expired: Vec<ExpiredRun> = ["held", "none", "behind", "recent"]
        .into_iter()
        .map(|target| ExpiredRun {
            location_id: east,
            target: target.to_owned(),
            run_id: Uuid::now_v7(),
            job_key: "orders".to_owned(),
            ended_at,
        })
        .collect();
    let transaction = begin(store, TransactionMode::Read).await.expect("begin");
    let (transaction, lost) = lost_runs(transaction, &expired, kept)
        .await
        .expect("lost runs");
    commit(transaction).await.expect("commit");
    lost.into_iter().map(|run| run.target).collect()
}

/// The losses read over two lost runs of `east`'s `dev`, one of its `prod` and one of archived `west`'s `dev`, each with the days since its newest lost run ended.
pub(crate) async fn seeded_losses(store: &ControlStore) -> Vec<(String, u64, i64)> {
    let east = add_location(store, ("east", false)).await;
    let west = add_location(store, ("west", true)).await;
    let base: DateTime<Utc> = whole_second_now();
    record_lost(store, (east, "dev"), base - TimeDelta::days(30)).await;
    record_lost(store, (east, "dev"), base - TimeDelta::days(31)).await;
    record_lost(store, (east, "prod"), base - TimeDelta::days(31)).await;
    record_lost(store, (west, "dev"), base - TimeDelta::days(30)).await;
    let transaction = begin(store, TransactionMode::Read).await.expect("begin");
    let (transaction, losses) = recall_losses(transaction).await.expect("losses");
    commit(transaction).await.expect("commit");
    losses
        .into_iter()
        .map(|loss| {
            assert_eq!(loss.location_id, east);
            (
                loss.target,
                loss.runs,
                (base - loss.latest_ended_at).num_days(),
            )
        })
        .collect()
}
