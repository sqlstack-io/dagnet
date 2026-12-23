//! `advance_group`: advance one member page after `after`.

use crate::runs::_helpers::groups::context::{
    advance_rows, member_page, page_context, with_members,
};
use crate::runs::_helpers::groups::decisions::{GroupStep, group_step, members_to_skip};
use crate::runs::_helpers::groups::lifecycle::{
    finish_group, group_change, skip_blocked_members, start_group,
};
use crate::runs::main::queue::unreadable_run_id::unreadable_run_id;
use crate::runs::models::JobGroupRun;
use crate::runs::types::MemberSkip;
use crate::runs::types::{RunChangeKind, RunHost, RunRequestFields};
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::decode_row::decode_row;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;
use uuid::Uuid;

/// Advance one member page after `after`. Return the last member for another page, or the parent ID to finish a settled group in a separate turn after its admission attempt.
pub async fn advance_group<H: RunHost>(
    transaction: ControlTransaction,
    (parent_id, after, origin): (Uuid, Option<Uuid>, Option<&str>),
    limits: &BTreeMap<String, NonZeroU32>,
    eligible: Option<&BTreeSet<(Uuid, String)>>,
) -> Result<(ControlTransaction, Option<Uuid>), ControlError> {
    let (mut transaction, mut rows) = advance_rows::<H>(transaction, parent_id).await?;
    let Some(first) = rows.first() else {
        let (transaction, rows) = query(
            transaction,
            "SELECT run_id FROM {prefix}runs WHERE run_id=$1 AND kind='group'",
            vec![Parameter::Id(parent_id)],
        )
        .await?;
        if rows.is_empty() {
            return Err(ControlError::Invalid("group run is missing".into()));
        }
        H::log(&format!(
            "group_parent_locked run_id={parent_id} action=retry_next_pass"
        ));
        return Ok((transaction, None));
    };
    let settled = first["settled"].as_i64() == Some(1);
    let unsuccessful = first["unsuccessful"].as_i64() == Some(1);
    let parent: JobGroupRun<H::Request> = decode_row(first.clone())?;
    let step = group_step::<H>(&parent, transaction.now);
    if step == GroupStep::Ended {
        return Ok((transaction, None));
    }
    rows.retain(|row| !row["kind"].is_null());
    let definitions = H::decode_definitions(parent.request_json.snapshot_id(), rows).await?;
    if settled && (step != GroupStep::Start || after == Some(parent_id)) {
        let (transaction, group) = with_members::<H>(transaction, (parent, definitions)).await?;
        return Ok((finish_group::<H>(transaction, &group, origin).await?, None));
    }
    let mut next = None;
    match step {
        GroupStep::Ended | GroupStep::Wait => {}
        GroupStep::Cancel => {
            let page;
            (transaction, page, next) = member_page(transaction, (parent_id, after), true).await?;
            for run_id in page
                .iter()
                .filter_map(|row| unreadable_run_id(row, "a group member to cancel"))
            {
                transaction = group_change::<H>(
                    transaction,
                    (
                        run_id,
                        H::Change::cancel_requested(
                            "system:group".into(),
                            "parent group cancellation requested".into(),
                        ),
                    ),
                    origin,
                )
                .await?;
            }
        }
        GroupStep::Skip if unsuccessful => {
            let page;
            (transaction, page, next) = member_page(transaction, (parent_id, after), false).await?;
            let (group, paged);
            (transaction, group, paged) =
                page_context::<H>(transaction, (parent, definitions), page).await?;
            let skips: Vec<MemberSkip<'_, H::Request>> = members_to_skip::<H>(&group)
                .into_iter()
                .filter(|(request, _)| paged.contains(&request.run_id()))
                .collect();
            transaction = skip_blocked_members::<H>(transaction, skips, origin).await?;
        }
        GroupStep::Skip => {}
        GroupStep::Start => {
            let (group, held_back);
            (transaction, group) = with_members::<H>(transaction, (parent, definitions)).await?;
            (transaction, held_back) =
                start_group::<H>(transaction, (&group, origin), limits, eligible).await?;
            if !held_back && settled {
                return Ok((transaction, Some(parent_id)));
            }
        }
    }
    Ok((transaction, next))
}
