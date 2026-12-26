//! The phases of one delivery pass: list the server's finished runs, open the target's store, copy what it lacks, and count what it still lacks.

use std::collections::BTreeSet;
use std::time::Instant;

use chrono::{DateTime, Utc};

use crate::recall_delivery::models::DeliveryTally;
use crate::recall_delivery::types::RecallDeliveryHost;
use crate::runs::models::{RecallDeliveryInvocation, RecallDeliveryRunCursor};

/// List the finished runs since `since` page by page, copying what the store lacks of each page before listing the next and counting what it still lacks; the store opens at the first page that lists anything, and closes when the pass ends. The first step that fails ends the pass with its error.
pub(crate) fn deliver_listed<H: RecallDeliveryHost>(
    host: &H,
    since: DateTime<Utc>,
    deadline: Instant,
) -> (DeliveryTally, Option<String>) {
    let mut tally: DeliveryTally = DeliveryTally::default();
    let mut sink: Option<H::Sink> = None;
    let mut after: Option<RecallDeliveryRunCursor> = None;
    let error: Option<String> = loop {
        let page = match host.list(since, after) {
            Ok(page) => page,
            Err(error) => break Some(error),
        };
        tally.run_log_days = page.run_log_days;
        tally.since = Some(since);
        let listed: Vec<RecallDeliveryInvocation> = page
            .invocations
            .into_iter()
            .filter(|invocation| started_since(invocation, since))
            .collect();
        if !listed.is_empty() {
            let opened: H::Sink = match sink.take().map_or_else(|| host.open_sink(), Ok) {
                Ok(opened) => opened,
                Err(error) => {
                    tally = count_backlog(tally, (&listed, &BTreeSet::new()));
                    break Some(error);
                }
            };
            let failure: Option<String>;
            (tally, failure) = copy_missing((host, &opened), (&listed, since, deadline), tally);
            sink = Some(opened);
            if let Some(error) = failure {
                break Some(error);
            }
        }
        match page.next {
            Some(next) => after = Some(next),
            None => break None,
        }
    };
    if let Some(sink) = sink {
        host.close_sink(sink);
    }
    (tally, error)
}

/// Whether the invocation started inside the store's retention, which is what the store keeps and what is asked of it; a start that does not parse counts as inside.
fn started_since(invocation: &RecallDeliveryInvocation, since: DateTime<Utc>) -> bool {
    invocation_start(invocation).is_none_or(|started| started >= since)
}

/// When the invocation started, when its start parses.
fn invocation_start(invocation: &RecallDeliveryInvocation) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(&invocation.invocation_started_at)
        .map_or(None, |started| Some(started.with_timezone(&Utc)))
}

/// `tally` with one page added: copy what the store lacks of it until the pass's deadline, then count what it still lacks, with the copy's failure. The store is asked only about invocations that started no earlier than the page's earliest start. A store that cannot be read counts the whole page as missing.
fn copy_missing<H: RecallDeliveryHost>(
    (host, sink): (&H, &H::Sink),
    (listed, since, deadline): (&[RecallDeliveryInvocation], DateTime<Utc>, Instant),
    tally: DeliveryTally,
) -> (DeliveryTally, Option<String>) {
    let ids: Vec<String> = listed
        .iter()
        .map(|invocation| invocation.invocation_id.clone())
        .collect();
    let earliest: DateTime<Utc> = listed
        .iter()
        .map(invocation_start)
        .collect::<Option<Vec<DateTime<Utc>>>>()
        .and_then(|starts| starts.into_iter().min())
        .unwrap_or(since);
    let copied = host
        .delivered(sink, (&ids, earliest))
        .map(|held| copy_unheld((host, sink), (listed, &held), deadline));
    let held = host.delivered(sink, (&ids, earliest));
    match (copied, held) {
        (Ok(((copied, incomplete), failure)), Ok(held)) => (
            count_backlog(
                DeliveryTally {
                    delivered: tally.delivered + copied,
                    incomplete: tally.incomplete + incomplete,
                    ..tally
                },
                (listed, &held),
            ),
            failure,
        ),
        (Err(error), _) | (_, Err(error)) => (
            count_backlog(tally, (listed, &BTreeSet::new())),
            Some(error),
        ),
    }
}

/// Copy each listed invocation not among `held`, oldest run first, until the deadline passes or one fails; how many it copied, how many of those with a stand-in header, and the failure. One still waiting for its header is not counted.
fn copy_unheld<H: RecallDeliveryHost>(
    (host, sink): (&H, &H::Sink),
    (listed, held): (&[RecallDeliveryInvocation], &BTreeSet<String>),
    deadline: Instant,
) -> ((u64, u64), Option<String>) {
    let (mut copied, mut incomplete): (u64, u64) = (0, 0);
    for invocation in listed {
        if held.contains(&invocation.invocation_id) {
            continue;
        }
        if Instant::now() >= deadline {
            break;
        }
        match host.copy_invocation(sink, invocation) {
            Ok(Some(own)) => {
                copied += 1;
                incomplete += u64::from(!own);
            }
            Ok(None) => {}
            Err(error) => return ((copied, incomplete), Some(error)),
        }
    }
    ((copied, incomplete), None)
}

/// `tally` with the listed invocations not among `held` added to the pass's backlog, keeping the earliest end of their runs.
fn count_backlog(
    tally: DeliveryTally,
    (listed, held): (&[RecallDeliveryInvocation], &BTreeSet<String>),
) -> DeliveryTally {
    listed
        .iter()
        .filter(|invocation| !held.contains(&invocation.invocation_id))
        .fold(tally, |tally, invocation| DeliveryTally {
            missing: tally.missing + 1,
            oldest_missing_at: Some(
                tally
                    .oldest_missing_at
                    .map_or(invocation.run_ended_at, |oldest| {
                        oldest.min(invocation.run_ended_at)
                    }),
            ),
            ..tally
        })
}
