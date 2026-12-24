//! Compile an asset snapshot's job groups as written into the groups its runs follow: each member's waits from node lineage, and its failure policy and start times.

use std::collections::{BTreeMap, BTreeSet};

use dagnet_control::scheduler::models::Schedule;
use dagnet_store::store::errors::ControlError;

use crate::declarations::_helpers::group_members::{member_policies, member_selections};
use crate::declarations::constants::WAIT_FOR_JOBS;
use crate::declarations::models::{AssetDeclarations, AuthoredJobGroup, JobDefinition};
use crate::declarations::types::PublishedGroups;
use crate::groups::main::group_waits::group_waits;
use crate::groups::models::JobGroupDefinition;

/// The groups `declarations` writes, compiled over node dependencies `deps`, each node with the nodes it reads; a group that can't run as written is refused.
pub(crate) fn compile_asset_groups(
    declarations: &AssetDeclarations,
    deps: &BTreeMap<String, BTreeSet<String>>,
) -> Result<PublishedGroups<serde_json::Value>, ControlError> {
    let mut groups: PublishedGroups<serde_json::Value> = BTreeMap::new();
    for (name, authored) in &declarations.job_groups {
        let zone: Option<&str> = match declarations
            .schedules
            .get(name)
            .map(|trigger| &trigger.schedule)
        {
            Some(Schedule::Cron { timezone, .. }) => Some(timezone),
            _ => None,
        };
        let group = compile(name, authored, &declarations.jobs, (deps, zone))?;
        groups.insert(name.clone(), group);
    }
    Ok(groups)
}

fn compile(
    name: &str,
    authored: &AuthoredJobGroup,
    jobs: &BTreeMap<String, JobDefinition<serde_json::Value>>,
    (deps, zone): (&BTreeMap<String, BTreeSet<String>>, Option<&str>),
) -> Result<JobGroupDefinition<JobDefinition<serde_json::Value>>, ControlError> {
    let refuse = |why: String| ControlError::Invalid(format!("Job group {name}: {why}"));
    if authored.retry.is_some() {
        return Err(refuse(
            "dgn server doesn't retry runs automatically; remove [retry]".into(),
        ));
    }
    if authored
        .dependencies
        .wait_for
        .as_deref()
        .is_some_and(|wait_for| wait_for != WAIT_FOR_JOBS)
    {
        return Err(refuse(format!("wait_for must be \"{WAIT_FOR_JOBS}\"")));
    }
    let selections = member_selections(&authored.jobs, jobs).map_err(refuse)?;
    let (exclusions, policies) = member_policies(authored, &selections, zone).map_err(refuse)?;
    let waits = group_waits(&selections, deps, (name, &exclusions), (|_| false, ""))?;
    let group = JobGroupDefinition {
        job: JobDefinition {
            description: authored.description.clone(),
            selection: selections.values().flatten().cloned().collect(),
            settings: BTreeMap::new(),
            pools: authored.pools.clone(),
            resolved_concurrency: None,
            select: None,
            exclude: None,
            targets: authored.targets.clone(),
            declared_at: None,
            owner: authored.owner.clone(),
            overlap: authored.overlap,
            on_failure: None,
            resources: None,
            work: serde_json::Value::Null,
        },
        jobs: waits.waits,
        wait_reasons: BTreeMap::new(),
        dependency_failure: policies.dependency_failure,
        start_by: policies.start_by,
        not_before: policies.not_before,
        not_waited_for: waits.not_waited_for,
        pin_version: authored.pin_version,
    };
    if let Some(member) = group.unusable_start_by() {
        return Err(refuse(format!(
            "{member}'s start_by needs on_failure = \"run\" and a valid time and zone"
        )));
    }
    if let Some(member) = group.unusable_not_before() {
        return Err(refuse(format!(
            "{member}'s not_before needs a valid time and zone"
        )));
    }
    if let Some(member) = group.unusable_exclusion() {
        return Err(refuse(format!(
            "{member} excludes a job it doesn't read from or still waits for"
        )));
    }
    Ok(group)
}
