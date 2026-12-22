use dagnet_store::store::main::begin::begin;
use dagnet_store::store::main::commit::commit;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlStore, Parameter, TransactionMode};

pub(crate) async fn claim_run(
    store: &ControlStore,
    location_id: uuid::Uuid,
    (run_id, claim_id): (uuid::Uuid, uuid::Uuid),
) {
    let snapshot = uuid::Uuid::now_v7();
    let (transaction, _) = query(begin(store,TransactionMode::Write).await.expect("begin"),
"INSERT INTO dgn_snapshots (snapshot_id,location_id,target,generation,git_dirty,environment_hash,dgn_version,manifest_digest,published_at) VALUES ($1,$2,'orders',1,false,'env','1','manifest','2020-01-01T00:00:00Z')",
vec![Parameter::Id(snapshot),Parameter::Id(location_id)]).await.expect("snapshot");
    let (transaction, _) = query(transaction,
"INSERT INTO dgn_runs (run_id,location_id,target,snapshot_id,kind,origin,root_run_id,requested_by,selection_json,request_json,write_set_digest,status,queued_at,node_counts_json,last_event_storage_id,worker_instance) VALUES ($1,$2,'orders',$3,'job','manual',$1,'admin','[]','{}','orders','running','2020-01-01T00:00:00Z','{}',1,$4)",
vec![Parameter::Id(run_id),Parameter::Id(location_id),Parameter::Id(snapshot),Parameter::Id(claim_id)]).await.expect("run");
    commit(transaction).await.expect("claim");
}
