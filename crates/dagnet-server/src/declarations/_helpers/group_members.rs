//! A job group's members as written: the nodes each builds, and how each waits, fails and starts.

use std::collections::{BTreeMap, BTreeSet};

use crate::declarations::models::{AuthoredJobGroup, JobDefinition, MemberPolicies};
use crate::groups::models::{DependencyFailure, StartBy};

/// Each member with the nodes its job selects; a member no job declares, or two members building one node, is refused.
pub(crate) fn member_selections(
    members: &[String],
    jobs: &BTreeMap<String, JobDefinition<serde_json::Value>>,
) -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    let mut selections: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut builder: BTreeMap<&str, &str> = BTreeMap::new();
    for member in members {
        let job = jobs
            .get(member)
            .ok_or_else(|| format!("no job {member} is declared for this target"))?;
        for key in &job.selection {
            if let Some(other) = builder.insert(key, member) {
                return Err(format!("{other} and {member} both build {key}"));
            }
        }
        selections.insert(member.clone(), job.selection.clone());
    }
    Ok(selections)
}

/// Each member's `wait_for` exclusions, and its failure policy and start times; a time without a zone is read in `zone`, the group schedule's. A member is skipped when one it waits for doesn't succeed unless it says to run anyway: the asset worker can't skip only the nodes downstream of a failure, so `partial` is refused.
pub(crate) fn member_policies(
    group: &AuthoredJobGroup,
    selections: &BTreeMap<String, BTreeSet<String>>,
    zone: Option<&str>,
) -> Result<(BTreeMap<String, BTreeSet<String>>, MemberPolicies), String> {
    let written = &group.dependencies.members;
    if let Some(unknown) = written
        .keys()
        .find(|member| !selections.contains_key(*member))
    {
        return Err(format!("[dependencies.{unknown}] names no member"));
    }
    let exclusions: BTreeMap<String, BTreeSet<String>> = written
        .iter()
        .filter_map(|(member, member_written)| {
            Some((
                member.clone(),
                member_written.wait_for.as_ref()?.exclude.clone(),
            ))
        })
        .collect();
    let group_failure: Option<DependencyFailure> = group.dependencies.on_failure;
    let mut policies = MemberPolicies::default();
    for member in selections.keys() {
        let member_written = written.get(member);
        let failure = member_written
            .and_then(|member_written| member_written.on_failure)
            .or(group_failure)
            .unwrap_or(DependencyFailure::Skip);
        if failure == DependencyFailure::Partial {
            return Err(format!(
                "{member}: on_failure = \"partial\" isn't supported for asset jobs; use \"skip\" or \"run\""
            ));
        }
        policies.dependency_failure.insert(member.clone(), failure);
        if let Some(at) =
            member_written.and_then(|member_written| member_written.start_by.as_deref())
        {
            policies
                .start_by
                .insert(member.clone(), time_of_day(member, at, zone)?);
        }
        if let Some(at) =
            member_written.and_then(|member_written| member_written.not_before.as_deref())
        {
            policies
                .not_before
                .insert(member.clone(), time_of_day(member, at, zone)?);
        }
    }
    Ok((exclusions, policies))
}

/// `written`, `HH:MM` or `HH:MM Zone`, read in `zone` when it names none.
fn time_of_day(member: &str, written: &str, zone: Option<&str>) -> Result<StartBy, String> {
    let (time, timezone) = match written.split_once(' ') {
        Some(parts) => parts,
        None => (
            written,
            zone.ok_or_else(|| {
                format!("{member}'s time {written} needs a time zone or a group schedule")
            })?,
        ),
    };
    Ok(StartBy {
        time: time.into(),
        timezone: timezone.into(),
    })
}
