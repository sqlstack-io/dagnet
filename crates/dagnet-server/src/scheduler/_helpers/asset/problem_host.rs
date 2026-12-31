//! A standalone server's targets are healthy unless their location worker went quiet: the server's own sandbox workers run their jobs, so only publishing and sensors wait for the agent.

use chrono::{DateTime, TimeDelta, Utc};
use uuid::Uuid;

use crate::health::constants::LOCATION_SILENCE_SECONDS;
use crate::location_health::models::{
    FailedDeploy, JobConcurrencyCapWarning, Observation, ProblemFact, ReportPhase,
};
use crate::location_health::types::LocationReport;
use crate::node_states::models::NoExtra;
use crate::platform::models::SnapshotRecord;
use crate::problems::types::{HostHealth, Observed, ProblemHost, ProblemScope, TargetReading};
use crate::scheduler::models::{AssetHealth, AssetLocationState, AssetReport, AssetRunHost};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

impl LocationReport for AssetReport {
    type DeployExtra = NoExtra;
    const UNSTATED_KINDS: &'static [&'static str] = &[];
    const ACCEPTS_CALENDAR_CHECK_INS: bool = true;
    fn target(&self) -> &str {
        &self.target
    }
    fn session_id(&self) -> Uuid {
        self.session_id
    }
    fn phase(&self) -> ReportPhase {
        match self.health {
            AssetHealth::Heartbeat => ReportPhase::CheckIn,
            AssetHealth::JobConcurrencyLimitCapped { .. } => ReportPhase::Other,
        }
    }
    fn failed_deploy(&self, _: DateTime<Utc>) -> Option<FailedDeploy<NoExtra>> {
        None
    }
    fn job_concurrency_limit_capped(
        snapshot: &SnapshotRecord,
        jobs: Vec<JobConcurrencyCapWarning>,
    ) -> Self {
        Self {
            event_id: snapshot.snapshot_id,
            session_id: Uuid::nil(),
            target: snapshot.target.clone(),
            health: AssetHealth::JobConcurrencyLimitCapped {
                generation: snapshot.generation,
                jobs,
            },
        }
    }
}

impl ProblemHost for AssetRunHost {
    type Report = AssetReport;
    type State = AssetLocationState;
    type Fact = ProblemFact;
    type Problems = NoExtra;
    type Health = NoExtra;

    fn state(
        observations: &[Observation<AssetReport>],
        (target, now): (&str, DateTime<Utc>),
    ) -> AssetLocationState {
        let check_ins: Vec<&Observation<AssetReport>> = observations
            .iter()
            .filter(|observation| {
                observation.report.target == target
                    && observation.report.phase() == ReportPhase::CheckIn
            })
            .collect();
        let silence = TimeDelta::seconds(LOCATION_SILENCE_SECONDS);
        if !check_ins.is_empty()
            && check_ins
                .iter()
                .all(|observation| now - observation.received_at > silence)
        {
            AssetLocationState::NotCheckingIn
        } else {
            AssetLocationState::Healthy
        }
    }

    fn fact_of(state: AssetLocationState, _: bool) -> ProblemFact {
        match state {
            AssetLocationState::Healthy => ProblemFact::Healthy,
            AssetLocationState::NotCheckingIn => ProblemFact::NotCheckingIn,
        }
    }

    fn failure(
        _: &[Observation<AssetReport>],
        _: AssetLocationState,
    ) -> Option<(DateTime<Utc>, Option<String>)> {
        None
    }

    async fn derived_observations(
        transaction: ControlTransaction,
        _: (Uuid, &str),
    ) -> Result<Observed<AssetReport>, ControlError> {
        Ok((transaction, Vec::new()))
    }

    async fn problems(
        &self,
        transaction: ControlTransaction,
        _: ProblemScope<'_, AssetReport>,
    ) -> Result<(ControlTransaction, NoExtra), ControlError> {
        Ok((transaction, NoExtra {}))
    }

    async fn target_health(
        &self,
        transaction: ControlTransaction,
        _: TargetReading<'_, AssetReport>,
    ) -> Result<HostHealth<Self>, ControlError> {
        Ok((transaction, (NoExtra {}, Vec::new())))
    }
}
