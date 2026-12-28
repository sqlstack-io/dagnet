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
use std::collections::BTreeSet;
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
    (store, output): (ControlStore, OutputStore),
    claim: (Uuid, Uuid),
    selection: BTreeSet<String>,
    mut pipe: tokio::process::ChildStderr,
) -> Option<String> {
    let mut state = UploadState::default();
    let mut bytes = [0; 8192];
    let mut pending: Vec<u8> = Vec::new();
    let mut lost = 0u64;
    let mut read_failed = false;
    let mut timer = tokio::time::interval(BATCH_WINDOW);
    loop {
        let end = tokio::select! {
            read=pipe.read(&mut bytes)=>match read {
                Ok(0)=>true,
                Ok(n)=>{
                    for &byte in &bytes[..n] {
                        if byte == 0x1e && !pending.is_empty() {
                            state.record(&selection, &pending);
                            pending.clear();
                        }
                        pending.push(byte);
                        if byte == b'\n' || pending.len() >= bytes.len() {
                            state.record(&selection, &pending);
                            pending.clear();
                        }
                    }
                    false
                }
                Err(error)=>{
                    read_failed = true;
                    let _=writeln!(std::io::stderr(),"Could not read run output: {error}");
                    true
                }
            },
            _=timer.tick()=>{state.seal();false}
        };
        if end {
            if !pending.is_empty() {
                state.record(&selection, &pending);
            }
            state.end_lines();
            state.seal();
        }
        while let Some(mut batch) = state.queued.pop_front() {
            batch.segments[0].dropped_bytes += lost;
            let mut attempts = 0;
            loop {
                match publish_output_batch::<AssetScheduler>(&store, &output, claim, batch.clone())
                    .await
                {
                    Ok(_) => {
                        lost = 0;
                        break;
                    }
                    Err(_) if attempts < crate::scheduler::constants::OUTPUT_RETRIES => {
                        attempts += 1;
                        tokio::time::sleep(std::time::Duration::from_millis(100 * attempts)).await;
                    }
                    Err(_) => {
                        let dropped = batch
                            .segments
                            .iter()
                            .map(|s| s.text.len() as u64)
                            .sum::<u64>();
                        lost += dropped;
                        state.summary.dropped_bytes += dropped;
                        let _ = writeln!(
                            std::io::stderr(),
                            "Could not store {lost} bytes of output for run {}",
                            claim.0
                        );
                        break;
                    }
                }
            }
        }
        if end {
            let total = state.summary.dropped_bytes;
            return if read_failed {
                Some("Run output incomplete: task process pipe read failed".into())
            } else if total > 0 {
                Some(format!(
                    "Run output incomplete: {total} bytes could not be stored"
                ))
            } else {
                None
            };
        }
    }
}

/// Unframed diagnostics from the interpreter belong to the run, never to a node.
impl UploadState {
    fn record(&mut self, selection: &BTreeSet<String>, bytes: &[u8]) {
        let now = chrono::Utc::now().trunc_subsecs(3);
        if let Some(data) = bytes.strip_prefix(b"\x1edgn")
            && let Ok((node, stream, data)) =
                serde_json::from_slice::<(String, OutputStream, Vec<u8>)>(data)
            && (node.is_empty() || selection.contains(&node))
        {
            let _ = std::io::stderr().write_all(&data);
            self.append((node, stream), (&data, now));
        } else {
            let _ = std::io::stderr().write_all(bytes);
            self.append((String::new(), OutputStream::Stderr), (bytes, now));
        }
    }
}
