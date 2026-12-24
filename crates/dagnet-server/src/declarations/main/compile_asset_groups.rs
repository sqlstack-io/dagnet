//! Compile an asset snapshot's job groups as written into the groups its runs follow: each member's waits from node lineage, and its failure policy and start times.

use std::collections::{BTreeMap, BTreeSet};

use dagnet_control::scheduler::models::Schedule;
use dagnet_store::store::errors::ControlError;

use crate::declarations::models::{AssetDeclarations, AuthoredJobGroup, JobDefinition};
use crate::groups::main::group_waits::group_waits;
use crate::groups::models::{DependencyFailure, JobGroupDefinition, StartBy};

/// Compile `declarations.job_groups` into `declarations.groups` over node dependencies `deps`, each node with the nodes it reads; a group that can't run as written is refused.
pub(crate) fn compile_asset_groups(
    declarations: &mut AssetDeclarations,
    deps: &BTreeMap<String, BTreeSet<String>>,
) -> Result<(), ControlError> {
    for (name, authored) in &declarations.job_groups {
        let zone = match declarations.schedules.get(name).map(|trigger| &trigger.schedule) {
            Some(Schedule::Cron { timezone, .. }) => Some(timezone.as_str()),
            _ => None,
        };
        let group = compile(name, authored, &declarations.jobs, (deps, zone))?;
        declarations.groups.insert(name.clone(), group);
    }
    Ok(())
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
        .is_some_and(|wait_for| wait_for != "job")
    {
        return Err(refuse("wait_for must be \"job\"".into()));
    }
    let mut selections: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut builder: BTreeMap<&str, &str> = BTreeMap::new();
    for member in &authored.jobs {
        let job = jobs
            .get(member)
            .ok_or_else(|| refuse(format!("no job {member} is declared for this target")))?;
        for key in &job.selection {
            if let Some(other) = builder.insert(key, member) {
                return Err(refuse(format!("{other} and {member} both build {key}")));
            }
        }
        selections.insert(member.clone(), job.selection.clone());
    }
    let members = &authored.dependencies.members;
    if let Some(unknown) = members.keys().find(|member| !selections.contains_key(*member)) {
        return Err(refuse(format!("[dependencies.{unknown}] names no member")));
    }
    let exclusions: BTreeMap<String, BTreeSet<String>> = members
        .iter()
        .filter_map(|(member, written)| {
            Some((member.clone(), written.wait_for.as_ref()?.exclude.clone()))
        })
        .collect();
    let waits = group_waits(&selections, deps, (name, &exclusions), (|_| false, ""))?;
    let group_failure = authored.dependencies.on_failure.unwrap_or_default();
    let time = |member: &str, written: &str| -> Result<StartBy, ControlError> {
        let (time, timezone) = match written.split_once(' ') {
            Some((time, timezone)) => (time, timezone),
            None => (
                written,
                zone.ok_or_else(|| {
                    refuse(format!(
                        "{member}'s time {written} needs a time zone or a group schedule"
                    ))
                })?,
            ),
        };
        Ok(StartBy {
            time: time.into(),
            timezone: timezone.into(),
        })
    };
    let mut start_by = BTreeMap::new();
    let mut not_before = BTreeMap::new();
    let mut dependency_failure = BTreeMap::new();
    for member in selections.keys() {
        let written = members.get(member);
        let failure = written
            .and_then(|written| written.on_failure)
            .unwrap_or(group_failure);
        if failure != DependencyFailure::Partial {
            dependency_failure.insert(member.clone(), failure);
        }
        if let Some(at) = written.and_then(|written| written.start_by.as_deref()) {
            start_by.insert(member.clone(), time(member, at)?);
        }
        if let Some(at) = written.and_then(|written| written.not_before.as_deref()) {
            not_before.insert(member.clone(), time(member, at)?);
        }
    }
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
        dependency_failure,
        start_by,
        not_before,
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
