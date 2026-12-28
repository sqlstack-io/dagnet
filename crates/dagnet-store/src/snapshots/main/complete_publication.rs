//! Fence a location response against its original request under the publication lock.
use crate::snapshots::_helpers::generations::{publish, stage};
use crate::snapshots::constants::DEFAULT;
use crate::snapshots::main::record_publication::record_publication;
use crate::snapshots::models::{Source, Target};
use crate::store::errors::ControlError;
use crate::store::main::{begin::begin, commit::commit, query::query};
use crate::store::models::{ControlStore, ControlTransaction, Parameter, TransactionMode};
use dagnet_core::snapshot::models::PreparedSnapshot;
use uuid::Uuid;

pub async fn complete_publication<F: Future<Output = Result<ControlTransaction, ControlError>>>(
    store: &ControlStore,
    (target, name, id): (&Target, &str, Uuid),
    outcome: Result<&PreparedSnapshot, &str>,
    project: impl FnOnce(ControlTransaction, i64) -> F,
) -> Result<Option<i64>, ControlError> {
    let mut args = target.key(name)?;
    args.push(Parameter::Id(id));
    let (tx, staged) = open_publication(store, target, outcome).await?;
    let (mut tx,mut rows) = query(tx,"SELECT source,generation,completed_at FROM {prefix}publications WHERE location_id=$1 AND target=$2 AND name=$3 AND snapshot_id=$4", args).await?;
    let row = rows
        .pop()
        .ok_or_else(|| ControlError::Invalid("Unknown snapshot request".into()))?;
    if !row["completed_at"].is_null() {
        commit(tx).await?;
        return Ok(row["generation"].as_i64());
    }
    let generation = match staged {
        Ok(staged) => {
            let source = crate::snapshots::_helpers::publication::checkout_source(row)?;
            tx = header(tx, target, id, (&source, &staged.prepared.manifest_digest)).await?;
            tx = publish(tx, id, staged, (name != DEFAULT).then_some(name)).await?;
            let result = query(tx,"SELECT COALESCE(MAX(generation),0)+1 AS next_generation FROM {prefix}publications WHERE location_id=$1 AND target=$2 AND name=$3",target.key(name)?).await?;
            tx = result.0;
            let generation = result.1[0]["next_generation"]
                .as_i64()
                .ok_or_else(|| ControlError::Invalid("Invalid snapshot generation".into()))?;
            if name == DEFAULT {
                tx = project(tx, generation).await?;
            }
            (tx, _) = record_publication(tx, (target, name, id), Ok(generation)).await?;
            Some(generation)
        }
        Err(message) => {
            (tx, _) = record_publication(tx, (target, name, id), Err(message)).await?;
            None
        }
    };
    commit(tx).await?;
    Ok(generation)
}

/// The shared header sequence is unique across the target. Publishers see the sequence for their name.
async fn header(
    tx: ControlTransaction,
    target: &Target,
    id: Uuid,
    (source, digest): (&Source, &str),
) -> Result<ControlTransaction, ControlError> {
    let now = tx.now;
    let (tx,_) = query(tx,"INSERT INTO {prefix}snapshots (snapshot_id,location_id,target,generation,git_revision,git_dirty,environment_hash,{prefix}version,manifest_digest,published_at) \
        SELECT $1,$2,$3,COALESCE(MAX(generation),0)+1,$4,$5,$6,$7,$8,$9 FROM {prefix}snapshots WHERE location_id=$2 AND target=$3",
        vec![Parameter::Id(id),Parameter::Id(target.location_id),Parameter::Text(target.target.clone()),Parameter::OptionalText(source.commit.clone()),Parameter::Boolean(source.dirty),Parameter::Text(source.env_hash.clone()),Parameter::Text(env!("CARGO_PKG_VERSION").into()),Parameter::Text(digest.into()),Parameter::Time(now)]).await?;
    Ok(tx)
}

async fn open_publication<'a>(
    store: &ControlStore,
    target: &'a Target,
    outcome: Result<&'a PreparedSnapshot, &'a str>,
) -> Result<
    (
        ControlTransaction,
        Result<crate::snapshots::models::StagedSnapshot<'a>, &'a str>,
    ),
    ControlError,
> {
    Ok(match outcome {
        Ok(prepared) => {
            let (tx, staged) =
                stage(store, (target.location_id, &target.target), None, prepared).await?;
            (tx, Ok(staged))
        }
        Err(message) => (begin(store, TransactionMode::Write).await?, Err(message)),
    })
}
