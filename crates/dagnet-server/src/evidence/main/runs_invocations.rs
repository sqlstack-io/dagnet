//! Many runs' Recall invocations in one statement per chunk: each scheduler's and, once claimed, its task process's.

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::evidence::constants::RUNS_PER_STATEMENT;
use crate::runs::constants::RUN_CLAIMED_EVENT;
use crate::runs::main::claims::claim_id::claim_id;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::main::query::query;
use dagnet_store::store::models::{ControlTransaction, Parameter};

/// Each run's `scheduler/<run>`, then `worker/<claim>` once its `run_claimed` event, keyed by the claim, is stored. Events are read by key alone, one lookup per run however many claims the store holds; filtering the type in SQL lets a planner walk every claim instead.
pub async fn runs_invocations(
    mut transaction: ControlTransaction,
    run_ids: &[Uuid],
) -> Result<(ControlTransaction, BTreeMap<Uuid, Vec<String>>), ControlError> {
    let mut namespaces: BTreeMap<Uuid, Vec<String>> = run_ids
        .iter()
        .map(|run_id| (*run_id, vec![format!("scheduler/{run_id}")]))
        .collect();
    for chunk in run_ids.chunks(RUNS_PER_STATEMENT) {
        let claims: BTreeMap<String, Uuid> = chunk
            .iter()
            .map(|run_id| (claim_id(*run_id).to_string(), *run_id))
            .collect();
        let placeholders: Vec<String> = (1..=claims.len())
            .map(|index| format!("${index}"))
            .collect();
        let claimed;
        (transaction, claimed) = query(
            transaction,
            &format!(
                "SELECT event_id, event_type FROM {{events}} WHERE event_id IN ({})",
                placeholders.join(", ")
            ),
            claims.keys().cloned().map(Parameter::Text).collect(),
        )
        .await?;
        for row in claimed {
            let event_id = row["event_id"].as_str().unwrap_or_default();
            if row["event_type"] != RUN_CLAIMED_EVENT {
                continue;
            }
            if let Some(run_id) = claims.get(event_id) {
                namespaces
                    .entry(*run_id)
                    .or_default()
                    .push(format!("worker/{event_id}"));
            }
        }
    }
    Ok((transaction, namespaces))
}
