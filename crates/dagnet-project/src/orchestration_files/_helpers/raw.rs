//! The file shapes serde reads before their values are checked.

use std::collections::BTreeMap;

use serde::Deserialize;
use toml::Spanned;

use crate::orchestration_files::models::{InitialStatus, Overlap};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawSchedule {
    pub(crate) cron: Option<Spanned<String>>,
    pub(crate) calendar: Option<Spanned<String>>,
    pub(crate) timezone: Spanned<String>,
    pub(crate) starts_at: Option<Spanned<String>>,
    #[serde(default)]
    pub(crate) default_status: InitialStatus,
}

/// `[retry]`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawRetry {
    pub(crate) attempts: Option<Spanned<i64>>,
    pub(crate) delay_seconds: Option<Spanned<i64>>,
}

#[derive(Deserialize)]
pub(crate) struct RawRun {
    pub(crate) name: Spanned<String>,
    pub(crate) description: Spanned<String>,
    #[serde(default)]
    pub(crate) targets: Vec<String>,
    pub(crate) owner: Option<Spanned<String>>,
    #[serde(default)]
    pub(crate) overlap: Overlap,
    #[serde(default)]
    pub(crate) job_concurrency_limits: BTreeMap<String, Spanned<i64>>,
    pub(crate) schedule: Option<Spanned<RawSchedule>>,
    pub(crate) retry: Option<Spanned<RawRetry>>,
}

#[derive(Deserialize)]
pub(crate) struct RawJobGroup {
    pub(crate) jobs: Vec<Spanned<String>>,
    #[serde(default)]
    pub(crate) pin_version: bool,
}
