//! Asset selections evaluate as `dgn build` resolves its selectors; assets have no project variables and their selectors name no past runs.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use uuid::Uuid;

use crate::runs::models::{SelectionProblem, SelectionVariables, VocabularyEntry};
use crate::runs::types::{Evaluated, PastRunsFound, SelectionHost};
use crate::scheduler::_helpers::asset::manual::{
    asset_nodes, bare_name, job_nodes, selected_nodes,
};
use crate::scheduler::constants::{ASSET_KIND, CHECK_KIND};
use crate::scheduler::models::{AssetNode, AssetRunHost, AssetVocabulary};
use dagnet_planner::plan::models::JobNodes;
use dagnet_store::store::errors::ControlError;
use dagnet_store::store::models::ControlTransaction;

impl SelectionHost for AssetRunHost {
    type Publication = (Vec<AssetNode>, JobNodes);
    type Vocabulary = AssetVocabulary;
    type PastRun = serde_json::Value;
    const AUDIT_KEY_PREFIX: Option<&'static str> = None;

    async fn publication(
        &self,
        transaction: ControlTransaction,
        (_, snapshot_id): ((Uuid, &str), Uuid),
    ) -> Result<(ControlTransaction, Arc<(Vec<AssetNode>, JobNodes)>), ControlError> {
        let (transaction, nodes) = asset_nodes(transaction, snapshot_id).await?;
        let (transaction, jobs) = job_nodes(transaction, snapshot_id).await?;
        Ok((transaction, Arc::new((nodes, jobs))))
    }

    async fn evaluate(
        &self,
        transaction: ControlTransaction,
        (_, (nodes, jobs)): ((Uuid, &str), &(Vec<AssetNode>, JobNodes)),
        selectors: (&str, &str),
    ) -> Result<(ControlTransaction, Evaluated), ControlError> {
        let keys = selected_nodes((nodes, jobs), selectors)
            .map(sorted_keys)
            .map_err(|message| Box::new(problem(message)));
        Ok((transaction, keys))
    }

    async fn vocabulary(
        &self,
        (snapshot_id, (nodes, _)): (Uuid, &(Vec<AssetNode>, JobNodes)),
    ) -> Result<AssetVocabulary, ControlError> {
        let mut tags: BTreeMap<String, u64> = BTreeMap::new();
        let mut kinds: BTreeMap<String, u64> = BTreeMap::new();
        for node in nodes {
            for tag in node.tags.iter().collect::<BTreeSet<_>>() {
                *tags.entry(tag.clone()).or_default() += 1;
            }
            let kind = if node.check { CHECK_KIND } else { ASSET_KIND };
            *kinds.entry(kind.to_owned()).or_default() += 1;
        }
        let names: BTreeSet<String> = nodes.iter().map(|node| bare_name(&node.key)).collect();
        Ok(AssetVocabulary {
            snapshot_id: Some(snapshot_id),
            tags: entries(tags),
            kinds: entries(kinds),
            names: names
                .into_iter()
                .map(|value| VocabularyEntry { value, count: 1 })
                .collect(),
        })
    }

    async fn variables(
        &self,
        transaction: ControlTransaction,
        _: (Uuid, (Uuid, &str), BTreeSet<String>),
        snapshot_id: Uuid,
    ) -> Result<(ControlTransaction, SelectionVariables), ControlError> {
        Ok((
            transaction,
            SelectionVariables {
                snapshot_id: Some(snapshot_id),
                ..SelectionVariables::default()
            },
        ))
    }

    async fn past_runs(
        &self,
        transaction: ControlTransaction,
        _: (Uuid, &str),
        ids: &BTreeSet<String>,
    ) -> Result<(ControlTransaction, PastRunsFound<serde_json::Value>), ControlError> {
        let read = if ids.is_empty() {
            Ok(BTreeMap::new())
        } else {
            Err("asset selectors name no past runs".to_owned())
        };
        Ok((transaction, read))
    }
}

/// The selected nodes' keys, sorted.
fn sorted_keys(selected: Vec<&AssetNode>) -> Vec<String> {
    let keys: BTreeSet<String> = selected.into_iter().map(|node| node.key.clone()).collect();
    keys.into_iter().collect()
}

/// Each counted value as a vocabulary entry, by value.
fn entries(counts: BTreeMap<String, u64>) -> Vec<VocabularyEntry> {
    counts
        .into_iter()
        .map(|(value, count)| VocabularyEntry { value, count })
        .collect()
}

/// The planner's refusal, with its leading error code, such as `C681`, split off.
fn problem(message: String) -> SelectionProblem {
    let (code, message) = match message.split_once(": ") {
        Some((code, rest))
            if code.len() > 1
                && code.starts_with(|first: char| first.is_ascii_uppercase())
                && code[1..].chars().all(|digit| digit.is_ascii_digit()) =>
        {
            (Some(code.to_owned()), rest.to_owned())
        }
        _ => (None, message),
    };
    SelectionProblem {
        code,
        message,
        help: None,
        location: None,
        suggestions: Vec::new(),
        refused: None,
    }
}
