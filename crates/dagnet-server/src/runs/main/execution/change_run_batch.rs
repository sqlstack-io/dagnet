//! A task process's queued lifecycle changes, applied in order a few writer turns at a time.

use crate::runs::constants::RUN_CHANGES_PER_TURN;
use crate::runs::main::lifecycle::change_run_in::change_run_in;
use crate::runs::models::RunAuthority;
use crate::runs::types::RunHost;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::write::write;
use dagnet_store::store::models::ControlStore;

/// Apply `requests` in order, `RUN_CHANGES_PER_TURN` to a writer turn, so other writers go between turns; a batch of at most that many is one transaction, all or none, which the scheduler relies on to end a run together with its lost task process's nodes; each answer says whether its change was new, so a retried batch, including one a failure cut short after some turns, is stored once. Each change is stamped after its run's newest event, so what is read back by time, such as `ctx.log` lines and node start and end times, keeps the order it was reported in, across batches as within one. A failure links under `origin`, the address people reach the UI at.
pub async fn change_run_batch<H: RunHost>(
    store: &ControlStore,
    (authority, requests): (RunAuthority<'_>, &[H::ChangeRequest]),
    origin: Option<&str>,
) -> Result<Vec<bool>, ControlError> {
    let mut applied = Vec::with_capacity(requests.len());
    for turn in requests.chunks(RUN_CHANGES_PER_TURN) {
        let answers = write(store, |mut transaction| async move {
            let mut answers = Vec::with_capacity(turn.len());
            for request in turn {
                let changed;
                (transaction, changed) =
                    change_run_in::<H>(transaction, (authority, request), origin).await?;
                answers.push(changed);
            }
            Ok((transaction, answers))
        })
        .await?;
        applied.extend(answers);
    }
    Ok(applied)
}
