//! Positions, unknown keys and value checks shared by job and group files.

use crate::orchestration_files::main::error_at::error_at;
use crate::orchestration_files::main::nonblank::nonblank;
use crate::orchestration_files::main::position::position;
use crate::orchestration_files::main::positioned::positioned;
use crate::orchestration_files::main::toml_error::toml_error;
use std::collections::BTreeMap;
use std::ops::Range;

use toml::Spanned;
use toml::de::DeTable;

use crate::orchestration_files::_helpers::raw::{RawRetry, RawRun, RawSchedule};
use crate::orchestration_files::constants::{
    ATTEMPTS_RANGE, RETRY_ATTEMPTS_KEY, RETRY_DELAY_KEY, RETRY_DELAY_RANGE, RETRY_TABLE,
};
use crate::orchestration_files::errors::FileError;
use crate::orchestration_files::models::{
    Positioned, RetryPolicy, RunFile, ScheduleFile, ScheduleSource,
};

/// Refuse a top-level key outside `allowed`, at the key, with the nearest known key as help.
pub(crate) fn check_keys(text: &str, allowed: &[&str], kind: &str) -> Result<(), FileError> {
    let table = DeTable::parse(text).map_err(|error| toml_error(text, &error))?;
    for key in table.get_ref().keys() {
        crate::rules::main::check_job_key::check_job_key(key.get_ref(), allowed, kind).map_err(
            |e| FileError {
                help: e.help,
                ..error_at(text, key.span().start, e.message)
            },
        )?;
    }
    Ok(())
}

/// A schedule's lines: its inline table's entry, or its `[schedule]` header (its whole span) through its last line before the next table.
fn schedule_lines(text: &str, span: Range<usize>) -> (usize, usize) {
    let first: usize = position(text, span.start).line;
    let last: usize = position(text, span.end.saturating_sub(1).max(span.start)).line;
    if !text[span.start..].starts_with('[') {
        return (first, last);
    }
    let body = text
        .lines()
        .enumerate()
        .skip(first)
        .take_while(|(_, line)| !line.trim_start().starts_with('['))
        .filter(|(_, line)| !line.trim().is_empty())
        .last();
    (first, body.map_or(last, |(index, _)| index + 1))
}

fn schedule(text: &str, raw: Spanned<RawSchedule>) -> Result<ScheduleFile, FileError> {
    let start: usize = raw.span().start;
    let lines = schedule_lines(text, raw.span());
    let raw: RawSchedule = raw.into_inner();
    let source: ScheduleSource = match (raw.cron, raw.calendar) {
        (Some(cron), None) => ScheduleSource::Cron(positioned(text, cron)),
        (None, Some(calendar)) => {
            ScheduleSource::Calendar(nonblank(text, calendar, "schedule calendar")?)
        }
        _ => {
            return Err(error_at(
                text,
                start,
                "schedule needs exactly one of `cron` or `calendar`".to_owned(),
            ));
        }
    };
    Ok(ScheduleFile {
        source,
        timezone: positioned(text, raw.timezone),
        starts_at: raw.starts_at.map(|starts_at| positioned(text, starts_at)),
        default_status: raw.default_status,
        lines,
    })
}

/// One `[retry]` number within `range`, if set.
fn retry_number<T: TryFrom<i64>>(
    text: &str,
    (key, value): (&str, Option<Spanned<i64>>),
    range: (i64, i64),
) -> Result<Option<T>, FileError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let start: usize = value.span().start;
    let number: i64 = value.into_inner();
    let invalid = || {
        error_at(
            text,
            start,
            format!(
                "{RETRY_TABLE} {key} must be a whole number from {} to {}",
                range.0, range.1
            ),
        )
    };
    if !(range.0..=range.1).contains(&number) {
        return Err(invalid());
    }
    T::try_from(number).map(Some).map_err(|_| invalid())
}

/// `[retry]`, checked.
fn retry(text: &str, raw: Option<Spanned<RawRetry>>) -> Result<Option<RetryPolicy>, FileError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let start: usize = raw.span().start;
    let raw: RawRetry = raw.into_inner();
    let attempts: Option<u8> = retry_number(
        text,
        (RETRY_ATTEMPTS_KEY, raw.attempts),
        (i64::from(ATTEMPTS_RANGE.0), i64::from(ATTEMPTS_RANGE.1)),
    )?;
    let delay_seconds: Option<u32> = retry_number(
        text,
        (RETRY_DELAY_KEY, raw.delay_seconds),
        (
            i64::from(RETRY_DELAY_RANGE.0),
            i64::from(RETRY_DELAY_RANGE.1),
        ),
    )?;
    let attempts: u8 = attempts.ok_or_else(|| {
        error_at(
            text,
            start,
            format!("{RETRY_TABLE} needs `{RETRY_ATTEMPTS_KEY}`"),
        )
    })?;
    Ok(Some(RetryPolicy {
        attempts,
        delay_seconds: delay_seconds.unwrap_or(RETRY_DELAY_RANGE.0),
    }))
}

/// The fields jobs and groups share, checked.
pub(crate) fn run_file(text: &str, raw: RawRun) -> Result<RunFile, FileError> {
    let owner: Option<Positioned<String>> = raw
        .owner
        .map(|owner| nonblank(text, owner, "owner"))
        .transpose()?;
    let mut job_concurrency_limits: BTreeMap<String, u32> = BTreeMap::new();
    for (job_concurrency_limit, amount) in raw.job_concurrency_limits {
        let slots = crate::rules::main::job_concurrency_limit_amount::job_concurrency_limit_amount(
            &job_concurrency_limit,
            *amount.get_ref(),
        )
        .map_err(|e| error_at(text, amount.span().start, e.message))?;
        job_concurrency_limits.insert(job_concurrency_limit, slots);
    }
    let name: Positioned<String> = nonblank(text, raw.name, "name")?;
    let description: String = nonblank(text, raw.description, "description")?.value;
    let scheduled: Option<ScheduleFile> = raw
        .schedule
        .map(|value| schedule(text, value))
        .transpose()?;
    let retry: Option<RetryPolicy> = retry(text, raw.retry)?;
    Ok(RunFile {
        name,
        description,
        targets: raw.targets,
        owner: owner.map(|owner| owner.value),
        overlap: raw.overlap,
        job_concurrency_limits,
        schedule: scheduled,
        retry,
    })
}
