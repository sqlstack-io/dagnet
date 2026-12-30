use crate::sandbox_workers::models::RunResources;
use crate::scheduler::models::TriggerStatus;
use chrono::{DateTime, Utc};
use dagnet_control::scheduler::models::Schedule;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;
use uuid::Uuid;

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct NamedNode {
    pub code: Option<NodeCode>,
    pub runs: Vec<crate::runs::models::NodeRunRecord>,
}

/// Only definitions and results of the chosen name. No schedule or sensor state is active here.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct NamedProject {
    pub snapshot_id: Uuid,
    pub vocabulary: crate::scheduler::models::AssetVocabulary,
    pub nodes: Vec<crate::scheduler::models::AssetNode>,
    pub states: BTreeMap<String, crate::scheduler::models::AssetNodeState>,
    pub providers: Vec<ProviderRecord>,
    pub jobs: Vec<
        JobDetailRecord<
            crate::scheduler::models::AssetDocument,
            Vec<crate::scheduler::models::AssetDocument>,
        >,
    >,
    pub schedules: BTreeMap<String, TriggerDefinition>,
    pub sensors: BTreeMap<String, crate::sensors::models::AssetSensor>,
}

/// Selections have already been resolved by the location worker against the compiled snapshot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobDefinition<W: Default + PartialEq> {
    pub description: String,
    pub selection: BTreeSet<String>,
    #[serde(default)]
    pub settings: BTreeMap<String, serde_json::Value>,
    /// Slots requested and available on the target for each named limit.
    #[serde(default, alias = "pools", skip_serializing_if = "BTreeMap::is_empty")]
    pub job_concurrency_limits: BTreeMap<String, JobConcurrencySlots>,
    /// The most of the job's nodes a run builds at once on the target; absent from older snapshots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_concurrency: Option<ResolvedConcurrency>,
    /// The selectors as written, for display; `selection` is what runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub select: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude: Option<String>,
    /// The targets the declaration is limited to; empty for every target.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub targets: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declared_at: Option<DeclaredAt>,
    /// Who answers for the job, as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Overlap::is_queue")]
    pub overlap: Overlap,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_failure: Option<OnFailure>,
    /// The run process container's limits for this job; the sandbox worker's `max_memory` caps memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resources: Option<RunResources>,
    /// What a run of the job does; the default command is omitted.
    #[serde(default, skip_serializing_if = "Self::is_default")]
    pub work: W,
}

impl<W: Default + PartialEq> JobDefinition<W> {
    fn is_default(work: &W) -> bool {
        *work == W::default()
    }
}
/// What a schedule tick or sensor request does while a run of the same job is active; people's requests always queue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Overlap {
    #[default]
    Queue,
    Skip,
}

impl Overlap {
    #[must_use]
    pub const fn is_queue(&self) -> bool {
        matches!(self, Self::Queue)
    }
}

/// A failed run reruns from failure up to `retries` times, each `retry_delay_seconds` after the last ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OnFailure {
    pub retries: u8,
    pub retry_delay_seconds: u32,
}

/// Where a declaration was written, relative to the project root.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DeclaredAt {
    pub path: String,
    pub line: u32,
}

/// A declaration's own source as written: a job or group file, a schedule's table, a sensor's decorated function.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DeclarationSource {
    /// Relative to the project root.
    pub source_file: String,
    /// The line `code` starts on.
    pub line: u32,
    pub code: String,
}

/// The `declarations` snapshot document: each job's and group's source by job key, each trigger's by name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedDeclarations {
    #[serde(default)]
    pub jobs: BTreeMap<String, DeclarationSource>,
    #[serde(default)]
    pub triggers: BTreeMap<String, DeclarationSource>,
}

/// The most of a job's nodes a run of it builds at once on its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ResolvedConcurrency {
    pub limit: u64,
}

/// How many slots of a job concurrency limit a job takes, and the job concurrency limit on the job's target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct JobConcurrencySlots {
    #[schema(value_type = u32)]
    pub amount: NonZeroU32,
    #[schema(value_type = u32)]
    pub limit: NonZeroU32,
}

/// A job concurrency limit a job takes: its slots, the job concurrency limit, and the other jobs and groups taking it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct JobConcurrencyLimitUse {
    pub job_concurrency_limit: String,
    /// The slots the job asks for.
    pub amount: u32,
    /// The project's limit on the target.
    pub limit: u32,
    /// This server's `job_concurrency_caps` entry for the location and target; absent when it sets none.
    pub cap: Option<u32>,
    /// The limit on this server: the project's limit, lowered to the cap.
    pub server_limit: u32,
    /// The job asks for more slots than `server_limit`, so on this server it takes the whole job concurrency limit.
    pub clamped: bool,
    pub shared_with: BTreeSet<String>,
}

/// Each sandbox worker's `job_concurrency_caps` on this server, by location and target.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerJobConcurrencyCaps {
    pub sandbox_workers: BTreeMap<(Uuid, String), BTreeMap<String, NonZeroU32>>,
}

impl ServerJobConcurrencyCaps {
    /// The caps of the sandbox worker serving `target` of `location_id`; none when no sandbox worker here serves it.
    #[must_use]
    pub fn on(&self, (location_id, target): (Uuid, &str)) -> BTreeMap<String, NonZeroU32> {
        self.sandbox_workers
            .get(&(location_id, target.to_owned()))
            .cloned()
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TriggerDefinition {
    pub description: String,
    pub job_key: String,
    pub schedule: Schedule,
    #[serde(default)]
    pub starts_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub default_status: TriggerStatus,
    /// The targets the declaration is limited to; empty for every target.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub targets: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declared_at: Option<DeclaredAt>,
}
/// A schedule's state before a republish: its timing columns, which always read, and its definition, `None` when an earlier release stored it in a form that no longer decodes.
#[derive(Clone, Debug)]
pub(crate) struct PreviousTriggerState {
    pub(crate) definition_json: Option<TriggerDefinition>,
    pub(crate) started_at: DateTime<Utc>,
    pub(crate) last_tick_for: Option<DateTime<Utc>>,
    pub(crate) status_override: Option<TriggerStatus>,
}

/// A schedule's stored state as read before a republish, with its definition still undecoded.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct StoredTriggerState {
    pub(crate) checkpoint_json: Option<crate::calendars::models::Checkpoint>,
    pub(crate) trigger_id: Uuid,
    pub(crate) snapshot_id: Uuid,
    pub(crate) removed_in_snapshot_id: Option<Uuid>,
    pub(crate) definition_json: serde_json::Value,
    pub(crate) started_at: DateTime<Utc>,
    pub(crate) last_tick_for: Option<DateTime<Utc>>,
    pub(crate) status_override: Option<TriggerStatus>,
}

/// Only the calendar times of a stored definition, read leniently to report which a republish drops when the rest no longer decodes.
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct StoredCalendarTimes {
    #[serde(default)]
    pub(crate) schedule: StoredSchedule,
}

/// A stored schedule's calendar times; any other kind has none.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum StoredSchedule {
    Calendar {
        #[serde(default)]
        times: Vec<DateTime<Utc>>,
    },
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct AssetDeclarations {
    #[serde(skip)]
    pub(crate) roles: BTreeMap<String, Vec<crate::access::types::RoleGrant>>,
    #[serde(default)]
    pub(crate) jobs: BTreeMap<String, JobDefinition<serde_json::Value>>,
    /// The job groups as written, which publication compiles into `groups`.
    #[serde(default)]
    pub(crate) job_groups: BTreeMap<String, AuthoredJobGroup>,
    #[serde(skip)]
    pub(crate) groups: BTreeMap<
        String,
        crate::groups::models::JobGroupDefinition<JobDefinition<serde_json::Value>>,
    >,
    #[serde(default)]
    pub(crate) schedules: BTreeMap<String, TriggerDefinition>,
    #[serde(default)]
    pub(crate) calendar_renewals: BTreeMap<String, crate::calendars::models::CalendarRenewal>,
    #[serde(default)]
    pub(crate) sensors: BTreeMap<String, crate::sensors::models::AssetSensor>,
}

/// A job or group of the current published snapshot. Settings are left out of person reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct JobRecord<S> {
    pub job_key: String,
    /// `job` or `job_group`; a group's selection is the union of its member jobs' selections.
    pub kind: crate::runs::models::RunKind,
    pub description: String,
    pub selection: BTreeSet<String>,
    /// Each job concurrency limit the job takes, by job concurrency limit name.
    pub job_concurrency_limits: Vec<JobConcurrencyLimitUse>,
    /// The job's own `concurrency` setting, nodes building at once in a run; absent uses the project's.
    pub concurrency: Option<u64>,
    /// The job's own `ignore_audit_failures` setting; absent uses the target's, then the project's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ignore_audit_failures: Option<bool>,
    /// The most of the job's nodes a run builds at once on the snapshot's target; absent for older snapshots.
    pub resolved_concurrency: Option<ResolvedConcurrency>,
    pub snapshot_id: Uuid,
    /// A job's selectors as written; absent for a group and for snapshots published before they were recorded.
    pub select: Option<String>,
    pub declared_at: Option<DeclaredAt>,
    pub owner: Option<String>,
    pub overlap: Overlap,
    pub on_failure: Option<OnFailure>,
    /// What a run of the job does, as the host shows it.
    pub work: S,
}

/// A `jobs` row as stored.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct StoredJob<W: Default + PartialEq> {
    pub job_key: String,
    pub kind: crate::runs::models::RunKind,
    pub snapshot_id: Uuid,
    pub definition_json: JobDefinition<W>,
}

/// Where a node's definition sits in the project: its file and the lines its function spans, first and last.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SourceLines {
    pub path: String,
    pub line: u32,
    pub end_line: u32,
}

/// Each file's text once, and each node's file and lines in it, as a compiled graph carries them.
#[derive(Clone, Debug, Deserialize)]
pub struct CompiledSources {
    pub files: BTreeMap<String, String>,
    pub nodes: BTreeMap<String, SourceLines>,
}

/// A node's source as the current snapshot published it: its file, the lines it spans and their text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct NodeCode {
    pub path: String,
    pub line: u32,
    pub end_line: u32,
    /// The node's own lines, `line` through `end_line`.
    pub source: String,
}

/// Providers the current snapshot declares; empty before a publish or when the project has none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ProvidersRead {
    pub snapshot_id: Option<Uuid>,
    pub providers: Vec<ProviderRecord>,
}

/// A provider as its location published it, from the class alone: never a setting value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ProviderRecord {
    pub name: String,
    /// The class as `module.qualname`.
    pub class: String,
    /// The class docstring.
    pub description: String,
    /// The file declaring the class, relative to the project.
    pub path: String,
    pub settings: Vec<ProviderSetting>,
    /// Code that injects the provider, in discovery order.
    pub used_by: Vec<ProviderConsumer>,
    /// Snapshot nodes that run that code.
    #[serde(default)]
    pub nodes: Vec<String>,
    /// Jobs whose selection includes one of those nodes.
    #[serde(default)]
    pub jobs: Vec<String>,
    /// Each of those jobs with the provider's nodes it selects, in node order.
    #[serde(default)]
    pub job_nodes: BTreeMap<String, Vec<String>>,
}

/// One declared setting field; its value stays in the location's environment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ProviderSetting {
    pub name: String,
    /// The annotation as written, such as `str` or `SecretStr | None`.
    #[serde(rename = "type")]
    pub type_name: String,
    pub required: bool,
    /// Whether the annotation is a pydantic secret type.
    pub secret: bool,
    /// The environment variable the setting is read from.
    pub env: String,
    pub description: Option<String>,
    /// Whether this required secret is unset in the location's environment.
    #[serde(default)]
    pub missing: bool,
}

/// Code that injects a provider: a node (keyed `kind:name`), an `event_exporter` or a `sink`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ProviderConsumer {
    pub kind: String,
    pub name: String,
}

/// A published trigger and its state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct TriggerRecord<T> {
    pub trigger_id: Uuid,
    pub name: String,
    /// The job or group a schedule starts; `None` for a sensor, whose function chooses.
    pub job_key: Option<String>,
    pub definition_json: T,
    pub status: TriggerStatus,
    pub last_tick_for: Option<DateTime<Utc>>,
    pub next_due_at: Option<DateTime<Utc>>,
}

/// A trigger as people list it, with its newest tick so a list needs no read per trigger.
#[derive(Clone, Debug, PartialEq, Serialize, utoipa::ToSchema)]
pub struct PersonTriggerRecord<T> {
    #[serde(flatten)]
    pub trigger: TriggerRecord<T>,
    /// A schedule's newest tick.
    pub latest_tick: Option<dagnet_control::scheduler::models::TickRecord>,
    /// A sensor's newest tick, as its own history lists it first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_sensor_tick: Option<crate::sensors::models::PersonSensorEvaluation>,
    /// A running schedule's next due times from `next_due_at` on, at most five; empty otherwise.
    pub upcoming: Vec<DateTime<Utc>>,
    /// A sensor whose latest ticks failed: since when and the event it is stuck on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sensor_failing: Option<crate::sensors::models::SensorFailing>,
    /// The trigger's source in the current snapshot; absent for snapshots published without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declaration: Option<DeclarationSource>,
}

/// One job or group as declared, for a person who may list the target.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct JobDetailRecord<S, V> {
    pub job_key: String,
    pub kind: crate::runs::models::RunKind,
    pub description: String,
    pub snapshot_id: Uuid,
    pub selection: BTreeSet<String>,
    /// Each job concurrency limit the job takes, by job concurrency limit name.
    pub job_concurrency_limits: Vec<JobConcurrencyLimitUse>,
    /// The job's own `concurrency` setting, nodes building at once in a run; absent uses the project's.
    pub concurrency: Option<u64>,
    /// The job's own `ignore_audit_failures` setting; absent uses the target's, then the project's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ignore_audit_failures: Option<bool>,
    /// The most of the job's nodes a run builds at once on the snapshot's target; absent for older snapshots.
    pub resolved_concurrency: Option<ResolvedConcurrency>,
    /// The settings a run executes with, as the host shows them.
    pub settings: BTreeMap<String, serde_json::Value>,
    /// The variables a run of the job sets, as the host shows them.
    pub variables: V,
    /// A group's member jobs in run order; empty for a job.
    pub members: Vec<crate::groups::models::JobMember>,
    /// The groups this job belongs to.
    pub member_of: BTreeSet<String>,
    pub select: Option<String>,
    pub exclude: Option<String>,
    /// Empty when the declaration applies to every target.
    pub targets: BTreeSet<String>,
    pub declared_at: Option<DeclaredAt>,
    /// The job's or group's file as published; absent for snapshots published without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declaration: Option<DeclarationSource>,
    /// The cursor type every selected cursor node shares; absent when none has a cursor or types differ.
    pub cursor_type: Option<String>,
    pub owner: Option<String>,
    pub overlap: Overlap,
    /// Also applies to the job inside a group run: the group retries it while the members that depend on it wait.
    pub on_failure: Option<OnFailure>,
    /// What a run of the job does, as on `JobRecord`.
    pub work: S,
}

/// A job group as its `orchestration/job_groups/*.toml` declares it, less its name and schedule.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AuthoredJobGroup {
    pub(crate) description: String,
    pub(crate) jobs: Vec<String>,
    #[serde(default)]
    pub(crate) pin_version: bool,
    #[serde(default)]
    pub(crate) dependencies: AuthoredDependencies,
    #[serde(default)]
    pub(crate) targets: BTreeSet<String>,
    #[serde(default)]
    pub(crate) owner: Option<String>,
    #[serde(default)]
    pub(crate) overlap: Overlap,
    #[serde(default, alias = "pools")]
    pub(crate) job_concurrency_limits: BTreeMap<String, JobConcurrencySlots>,
    #[serde(default)]
    pub(crate) on_failure: Option<OnFailure>,
}

/// A group's `[dependencies]`: its own `wait_for` and `on_failure`, and a table per member.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct AuthoredDependencies {
    #[serde(default)]
    pub(crate) wait_for: Option<String>,
    #[serde(default)]
    pub(crate) on_failure: Option<crate::groups::models::DependencyFailure>,
    #[serde(flatten)]
    pub(crate) members: BTreeMap<String, AuthoredMember>,
}

/// One member's `[dependencies.<job>]`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AuthoredMember {
    #[serde(default)]
    pub(crate) on_failure: Option<crate::groups::models::DependencyFailure>,
    #[serde(default)]
    pub(crate) wait_for: Option<AuthoredExclusions>,
    #[serde(default)]
    pub(crate) start_by: Option<String>,
    #[serde(default)]
    pub(crate) not_before: Option<String>,
}

/// `wait_for = { exclude = [...] }`: members a member reads from without waiting for them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AuthoredExclusions {
    pub(crate) exclude: BTreeSet<String>,
}

/// How each member of a job group fails and starts, for the members that don't take the defaults.
#[derive(Debug, Default)]
pub(crate) struct MemberPolicies {
    pub(crate) dependency_failure: BTreeMap<String, crate::groups::models::DependencyFailure>,
    pub(crate) start_by: BTreeMap<String, crate::groups::models::StartBy>,
    pub(crate) not_before: BTreeMap<String, crate::groups::models::StartBy>,
}

/// The jobs and groups an asset snapshot declares, as its `definitions` document stores them.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AssetDefinitions {
    #[serde(default)]
    pub jobs: BTreeMap<String, JobDefinition<serde_json::Value>>,
    #[serde(default)]
    pub job_groups: BTreeMap<
        String,
        crate::groups::models::JobGroupDefinition<JobDefinition<serde_json::Value>>,
    >,
}
