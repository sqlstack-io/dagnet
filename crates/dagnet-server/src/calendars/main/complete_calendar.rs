use crate::calendars::main::accept::accept;
use crate::calendars::{
    _helpers::live::{current, fail, restore},
    models::{CalendarAnswer, CalendarReply, Live, Pending, ServingInterval},
};
use dagnet_control::scheduler::{constants::MAX_TICKS_PER_BATCH, models::Schedule};
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, query_records::query_records},
    models::{ControlStore, Parameter as P, TransactionMode},
};
use uuid::Uuid;

pub async fn complete_calendar(
    store: &ControlStore,
    (location, target): (Uuid, &str),
    reply: CalendarReply,
) -> Result<String, ControlError> {
    let tx = begin(store, TransactionMode::Write).await?;
    let q = &reply.request;
    let (tx, mut rows) = query_records::<Pending>(
        tx,
        "SELECT q.request_json, q.attempt, r.outcome \
             FROM {prefix}calendar_requests q \
             LEFT JOIN {prefix}calendar_results r ON r.request_id=q.request_id \
             WHERE q.request_id=$1 AND q.location_id=$2 AND q.target=$3",
        vec![P::Id(q.request_id), P::Id(location), P::Text(target.into())],
    )
    .await?;
    let pending = rows
        .pop()
        .filter(|row| row.request_json == *q)
        .ok_or(ControlError::Fenced(None))?;
    if let Some(outcome) = pending.outcome {
        commit(tx).await?;
        return Ok(outcome);
    }
    let (tx, live) = current(tx, q.trigger_id).await?;
    let mut live = live
        .filter(|row| {
            row.activation == q.activation
                && row.snapshot_id == q.snapshot_id
                && row.environment_hash == q.environment_hash
                && row.checkpoint_json.manifest_digest == q.manifest_digest
                && matches!(&row.checkpoint_json.definition.schedule,Schedule::Calendar{refresh_at,..} if *refresh_at==q.refresh_at)
                && row.checkpoint_json.renewal.evaluated_through == q.start
        })
        .ok_or(ControlError::Fenced(None))?;
    if tx.now >= q.expires_at {
        commit(fail(tx, &pending, "expired").await?).await?;
        return Ok("expired".into());
    }
    let (tx, intervals) = if q.start < live.checkpoint_json.activated_at {
        query_records::<ServingInterval>(tx,
            "SELECT a.completed_at AS started_at, d.completed_at AS ended_at \
             FROM {prefix}calendar_results d JOIN {prefix}calendar_results a ON a.request_id=d.activation \
             WHERE d.trigger_id=$1 AND d.snapshot_id=$2 AND d.outcome='deactivated' \
             AND d.completed_at>$3 ORDER BY d.completed_at",
            vec![P::Id(q.trigger_id), P::Id(q.snapshot_id), P::Time(q.start)]).await?
    } else {
        (tx, Vec::new())
    };
    if let Err(reason) = merge(&mut live, reply, (tx.now, &intervals)) {
        commit(fail(tx, &pending, reason).await?).await?;
        return Ok("failed".into());
    }
    let tx = accept(
        tx,
        (live.trigger_id, live.snapshot_id, live.activation),
        (pending.request_json.request_id, &live.checkpoint_json),
    )
    .await?;
    commit(restore(tx, &live).await?).await?;
    Ok("renewed".into())
}

fn merge(
    live: &mut Live,
    reply: CalendarReply,
    (now, intervals): (chrono::DateTime<chrono::Utc>, &[ServingInterval]),
) -> Result<(), &'static str> {
    let (dates, end, next) = match reply.answer {
        CalendarAnswer::CallbackFailed => return Err("callback_failed"),
        CalendarAnswer::SourceUnavailable => return Err("source_unavailable"),
        CalendarAnswer::Unsupported => return Err("unsupported"),
        CalendarAnswer::Completed {
            times,
            evaluated_through,
            refresh_at,
        } => (times, evaluated_through, refresh_at),
    };
    let q = reply.request;
    let checkpoint = &mut live.checkpoint_json;
    let Schedule::Calendar { times, refresh_at } = &mut checkpoint.definition.schedule else {
        return Err("invalid_calendar");
    };
    if end != q.end
        || next <= now
        || next >= end
        || dates.len() > MAX_TICKS_PER_BATCH
        || dates.iter().any(|date| *date < q.start || *date >= end)
    {
        return Err("invalid_window");
    }
    times.extend(dates.into_iter().filter(|date| {
        *date >= checkpoint.activated_at
            || intervals
                .get(intervals.partition_point(|period| period.ended_at <= *date))
                .is_some_and(|period| period.started_at <= *date)
    }));
    times.retain(|date| {
        *date >= live.started_at && live.last_tick_for.is_none_or(|cursor| *date > cursor)
    });
    if times.len() > MAX_TICKS_PER_BATCH {
        return Err("calendar_full");
    }
    checkpoint.renewal.evaluated_through = end;
    *refresh_at = next;
    Ok(())
}
