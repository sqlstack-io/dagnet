use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::acknowledgements::models::ProblemTier;
use crate::location_health::models::{
    FailedDeploy, JobConcurrencyCapWarning, ProblemFact, ReportPhase,
};
use crate::platform::models::SnapshotRecord;

/// One health report a location sends, or a check-in row its instance keeps.
pub trait LocationReport:
    Serialize + DeserializeOwned + Clone + std::fmt::Debug + utoipa::ToSchema + Send + Sync + 'static
{
    /// What a failed deploy carries beside the server's fields.
    type DeployExtra: Serialize
        + Clone
        + PartialEq
        + std::fmt::Debug
        + utoipa::ToSchema
        + Send
        + Sync;
    /// Report kinds that say nothing of the location's state; reads leave them out so they don't crowd out those that do.
    const UNSTATED_KINDS: &'static [&'static str];
    /// Whether this report format accepts DagNet's calendar poll as a check-in.
    const ACCEPTS_CALENDAR_CHECK_INS: bool = false;
    /// The target the report is about.
    fn target(&self) -> &str;
    /// The location process that sent it.
    fn session_id(&self) -> Uuid;
    /// Where in an instance's life the report falls.
    fn phase(&self) -> ReportPhase;
    /// The deploy this report says failed, received at `attempted_at`; `None` for any other report.
    fn failed_deploy(
        &self,
        attempted_at: chrono::DateTime<chrono::Utc>,
    ) -> Option<FailedDeploy<Self::DeployExtra>>;
    /// The report of this server's job concurrency caps clamping jobs of `snapshot`.
    fn job_concurrency_limit_capped(
        snapshot: &SnapshotRecord,
        warnings: Vec<JobConcurrencyCapWarning>,
    ) -> Self;
}

/// A host's open facts about a target, worst first by `Ord`: every fact the server detects, and the host's own.
pub trait HealthFact:
    Copy + Ord + Serialize + utoipa::ToSchema + From<ProblemFact> + Send + Sync + 'static
{
    /// Red when it stops the target's runs, amber otherwise; none when nothing is open.
    fn tier(self) -> Option<ProblemTier>;
    /// The tier of an open problem of this kind, which every problem the server lists carries.
    fn problem_tier(self) -> ProblemTier {
        self.tier().unwrap_or(ProblemTier::NeedsAttention)
    }
}
