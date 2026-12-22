//! The supervisor owns the output store and claim. Project code only writes to the pipe.
use crate::changes::models::Change;
use crate::run_output::{
    constants::BATCH_WINDOW,
    main::publish_output_batch::publish_output_batch,
    models::{OutputStore, OutputStream, UploadState},
    types::OutputProgress,
};
use crate::scheduler::models::AssetScheduler;
use chrono::SubsecRound;
use dagnet_store::store::models::{ChangeKey, ControlStore};
use std::io::Write;
use tokio::io::AsyncReadExt;
use uuid::Uuid;

impl OutputProgress for AssetScheduler {
    const NOTIFICATIONS: &'static str = "SELECT COUNT(pg_notify('{prefix}changes_' || md5(current_schema()), \
        jsonb_build_object('Changed', jsonb_build_object('location_id', location_id, \
        'target_hash', encode(sha256(convert_to(target,'UTF8')),'hex'), 'topic', topic))::text)) AS notified \
        FROM {prefix}runs CROSS JOIN (VALUES (jsonb_build_object('Run', $1::uuid)), (to_jsonb('NodeStatus'::text))) AS topics(topic) \
        WHERE run_id=$1";
    fn progress(run_id: Uuid) -> ChangeKey {
        Change::RunProgress(run_id).into()
    }
}

pub(super) async fn capture(
    store: ControlStore,
    output: OutputStore,
    claim: (Uuid, Uuid),
    mut pipe: tokio::process::ChildStderr,
) {
    let mut state = UploadState::default();
    let mut bytes = [0; 8192];
    let mut timer = tokio::time::interval(BATCH_WINDOW);
    loop {
        let end = tokio::select! {
            read=pipe.read(&mut bytes)=>match read {
                Ok(0)=>true,
                Ok(n)=>{
                    let _=std::io::stderr().write_all(&bytes[..n]);
                    state.append((String::new(),OutputStream::Stderr),(&bytes[..n],chrono::Utc::now().trunc_subsecs(3)));
                    false
                }
                Err(error)=>{
                    let _=writeln!(std::io::stderr(),"Could not read run output: {error}");
                    true
                }
            },
            _=timer.tick()=>{state.seal();false}
        };
        if end {
            state.end_lines();
            state.seal();
        }
        while let Some(batch) = state.queued.pop_front() {
            if publish_output_batch::<AssetScheduler>(&store, &output, claim, batch)
                .await
                .is_err()
            {
                let _ = writeln!(
                    std::io::stderr(),
                    "Could not store output for run {}",
                    claim.0
                );
            }
        }
        if end {
            return;
        }
    }
}
