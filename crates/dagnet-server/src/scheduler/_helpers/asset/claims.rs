//! A run process takes the entire frozen selection, so it must own every write before launch.
use crate::runs::main::claims::{
    commit_claim::commit_claim, publish_claim::publish_claim, reserve_claims::reserve_claims,
    waiting_nodes::waiting_nodes,
};
use crate::runs::main::groups::member_not_waited_for::member_not_waited_for;
use crate::runs::main::groups::member_on_newest::member_on_newest;
use crate::runs::main::groups::member_ready::member_ready;
use crate::runs::main::queue::queued_page::queued_page;
use crate::runs::models::JobGroupContext;
use crate::runs::types::RunProcessClaim;
use crate::sandbox_workers::models::SandboxWorkerScope;
use crate::scheduler::_helpers::asset::events::append;
use crate::scheduler::models::{AssetClaim, AssetRun, AssetRunHost};
use dagnet_control::scheduler::{main::check_lease::check_lease, models::SchedulerLease};
use dagnet_store::store::{
    errors::ControlError,
    main::{begin::begin, commit::commit, query::query},
    models::{ControlStore, ControlTransaction, LeaseStep, Parameter, TransactionMode},
};
use uuid::Uuid;

impl RunProcessClaim for AssetClaim {
    type Request = AssetRun;
    fn claimed(claim_id: Uuid, request: AssetRun, _: Option<String>) -> Self {
        Self { claim_id, request }
    }
    fn claim_id(&self) -> Uuid {
        self.claim_id
    }
    fn request(&self) -> &AssetRun {
        &self.request
    }
}

impl AssetClaim {
    pub async fn next(
        (store, lease): (&ControlStore, &SchedulerLease),
        scope: SandboxWorkerScope<'_>,
    ) -> Result<Option<Self>, ControlError> {
        let tx = begin(store, TransactionMode::Write).await?;
        let (tx, claim) = Self::reserve(
            (tx, lease),
            (scope.location_id, scope.target),
            scope.pool_caps,
            None,
        )
        .await?;
        if let Some(claim) = &claim {
            commit_claim(tx, lease, claim.request.run_id, false).await?;
        } else {
            commit(tx).await?;
        }
        Ok(claim)
    }

    /// Leave the candidate savepoint open until the caller has issued its credentials.
    pub(crate) async fn reserve(
        (tx, lease): (ControlTransaction, &SchedulerLease),
        (location, target): (Uuid, &str),
        caps: &std::collections::BTreeMap<String, std::num::NonZeroU32>,
        session: Option<Uuid>,
    ) -> Result<(ControlTransaction, Option<Self>), ControlError> {
        let mut tx = check_lease(
            tx,
            lease,
            LeaseStep {
                name: "claiming an asset run",
                run_id: None,
            },
        )
        .await?;
        let mut after = None;
        let mut groups: std::collections::BTreeMap<Uuid, JobGroupContext<AssetRunHost>> =
            std::collections::BTreeMap::new();
        loop {
            let (page, bad);
            (tx, (page, bad)) = queued_page::<AssetRun>(
                tx,
                after.as_ref(),
                Some((location, target)),
                async |tx, _| Ok((tx, Default::default())),
            )
            .await?;
            if let Some((run, detail)) = bad {
                return Err(ControlError::Invalid(format!(
                    "Cannot decode queued run {run}: {detail}"
                )));
            }
            if page.is_empty() {
                return Ok((tx, None));
            }
            for (mut candidate, _, waiting_parent) in page {
                if waiting_parent {
                    after = Some(candidate);
                    continue;
                }
                let request = &candidate.request_json;
                if request.location_id != location || request.target != target {
                    return Err(ControlError::Invalid(
                        "Queued run does not belong to sandbox worker".into(),
                    ));
                }
                let ready;
                (tx, (groups, ready)) = member_ready::<AssetRunHost>(tx, request, groups).await?;
                if !ready {
                    after = Some(candidate);
                    continue;
                }
                (tx, _) = query(tx, "SAVEPOINT candidate_claim", vec![]).await?;
                let starting;
                (tx, starting) = member_on_newest::<AssetRunHost>(tx, request).await?;
                let reserved;
                (tx, reserved) = reserve_claims(tx, &starting, caps, None).await?;
                if reserved {
                    let run = starting.run_id;
                    let claim;
                    (tx, claim) = publish_claim::<Self, _>(
                        tx,
                        starting,
                        member_not_waited_for::<AssetRunHost>,
                        async |tx, ids, kind, payload| {
                            let (tx, cursors) = append(tx, vec![(ids, kind, payload)]).await?;
                            Ok((tx, cursors[0]))
                        },
                    )
                    .await?;
                    let waits;
                    (tx, waits) = waiting_nodes(tx, run).await?;
                    let mut ready = waits.is_empty();
                    if ready && let Some(session) = session {
                        let pinned;
                        (tx, pinned) = query(tx,
                            "UPDATE {prefix}runs SET sandbox_worker_session_id=$2 WHERE run_id=$1 \
                             AND snapshot_id=$3 AND EXISTS (SELECT 1 FROM {prefix}publications p \
                             JOIN {prefix}snapshots s ON s.snapshot_id=p.snapshot_id \
                             WHERE p.snapshot_id=$3 AND p.location_id=$4 AND p.target=$5 \
                             AND p.generation IS NOT NULL AND s.{prefix}version=$6) RETURNING run_id",
                            vec![Parameter::Id(run),Parameter::Id(session),Parameter::Id(claim.request.snapshot_id),
                                 Parameter::Id(location),Parameter::Text(target.into()),Parameter::Text(env!("CARGO_PKG_VERSION").into())]).await?;
                        ready = !pinned.is_empty();
                    }
                    if ready {
                        return Ok((tx, Some(claim)));
                    }
                    candidate.request_json = claim.request;
                }
                (tx, _) = query(tx, "ROLLBACK TO SAVEPOINT candidate_claim", vec![]).await?;
                (tx, _) = query(tx, "RELEASE SAVEPOINT candidate_claim", vec![]).await?;
                after = Some(candidate);
            }
        }
    }
}
