//! A target's failed deploy: the newest load its location reported failing after the current publication.

use chrono::{DateTime, Utc};

use crate::location_health::models::{FailedDeploy, Observation};
use crate::location_health::types::LocationReport;

/// The newest failed load in `observations`, newest first, received after `published_at`; none once a later publication succeeded.
pub fn failed_deploy<R: LocationReport>(
    observations: &[Observation<R>],
    published_at: Option<DateTime<Utc>>,
) -> Option<FailedDeploy<R::DeployExtra>> {
    observations
        .iter()
        .filter(|observation| published_at.is_none_or(|at| observation.received_at > at))
        .find_map(|observation| observation.report.failed_deploy(observation.received_at))
}
