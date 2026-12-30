//! Typed job and job group files.

use std::collections::BTreeMap;

use serde::Deserialize;
/// Whether a run that starts while one is active waits (`queue`) or is dropped (`skip`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Overlap {
    #[default]
    Queue,
    Skip,
}

/// Whether a schedule starts running or paused when first published.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InitialStatus {
    #[default]
    Running,
    Paused,
}

/// A `[retry]` table: run at most `attempts` times in all, each rerun from failure `delay_seconds` after the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetryPolicy {
    pub attempts: u8,
    pub delay_seconds: u32,
}

/// When a group member starts: once the jobs it reads from end (`job`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WaitFor {
    #[default]
    Job,
}

/// What a group member does when a job it depends on failed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DependencyFailure {
    /// Build what can still be built, skipping nodes downstream of the failure.
    #[default]
    Partial,
    /// Do not run the member.
    Skip,
    /// Run every node regardless.
    Run,
}

/// The time of day a group member stops waiting for the jobs it depends on and starts anyway, in a group run a schedule or sensor started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartBy {
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
    /// The zone written after the time; `None` reads the time in the zone of the group's schedule.
    pub timezone: Option<String>,
}

/// One level of a group's `[dependencies]`: the group default or one member's override.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DependencySettings {
    pub wait_for: Option<WaitFor>,
    pub on_failure: Option<DependencyFailure>,
    /// A member's latest start, where its value is written; only a member override sets it.
    pub start_by: Option<Positioned<StartBy>>,
    /// A member's earliest start, a time of day read as `start_by` is, where its value is written; only a member override sets it.
    pub not_before: Option<Positioned<StartBy>>,
    /// The other members `wait_for = { exclude = [...] }` keeps a member from waiting for, each where it is written; only a member override sets it.
    pub exclude: Vec<Positioned<String>>,
}

/// A group's `[dependencies]` table: defaults, and per-member overrides keyed by job name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JobGroupDependencies {
    pub defaults: DependencySettings,
    pub members: BTreeMap<String, DependencySettings>,
}

/// A 1-based line and column in a declaration file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct FilePosition {
    pub line: usize,
    pub column: usize,
}

/// A value and where it is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Positioned<T> {
    pub value: T,
    pub position: FilePosition,
}

/// What starts a job or group on its own: a cron expression or a named calendar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScheduleSource {
    Cron(Positioned<String>),
    Calendar(Positioned<String>),
}

/// A job's or group's `schedule` table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleFile {
    pub source: ScheduleSource,
    pub timezone: Positioned<String>,
    /// RFC 3339 as written; compile checks it and publication parses it.
    pub starts_at: Option<Positioned<String>>,
    pub default_status: InitialStatus,
    /// The 1-based first and last lines it is written on: its `schedule = { ... }` entry or `[schedule]` table.
    pub lines: (usize, usize),
}

/// The fields jobs and groups share.
#[derive(Clone, Debug, PartialEq)]
pub struct RunFile {
    pub name: Positioned<String>,
    pub description: String,
    pub targets: Vec<String>,
    pub owner: Option<String>,
    pub overlap: Overlap,
    /// Each job concurrency limit the run takes, with how many of its slots.
    pub job_concurrency_limits: BTreeMap<String, u32>,
    pub schedule: Option<ScheduleFile>,
    pub retry: Option<RetryPolicy>,
}

/// One `orchestration/job_groups/**.toml` file.
#[derive(Clone, Debug, PartialEq)]
pub struct JobGroupFile {
    pub run: RunFile,
    pub jobs: Vec<Positioned<String>>,
    /// `[dependencies]`; every override names a job in `jobs`.
    pub dependencies: JobGroupDependencies,
    /// Whether every member runs the version the group started on, rather than the newest when it starts.
    pub pin_version: bool,
}
