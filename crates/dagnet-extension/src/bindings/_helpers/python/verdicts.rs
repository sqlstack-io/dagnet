//! Project the shared execution graph's outcomes into standalone node decisions.

use dagnet_engine::execution_graph::main::execution_graph::execution_graph;
use dagnet_engine::execution_graph::main::record_outcome::record_outcome;
use dagnet_engine::execution_graph::main::skip_reason::skip_reason;
use dagnet_engine::execution_graph::main::verdict::verdict;
use dagnet_engine::execution_graph::models::{
    ExecutionGraph, Outcome, Outcomes, SkipCause, Verdict,
};
use pyo3::{pyclass, pymethods};

#[pyclass(module = "dagnet._native")]
pub(crate) struct BuildVerdicts {
    graph: ExecutionGraph,
    outcomes: Outcomes,
}

#[pymethods]
impl BuildVerdicts {
    #[new]
    fn new(parents: Vec<(String, Vec<String>)>) -> Self {
        let nodes: Vec<String> = parents.iter().map(|(key, _)| key.clone()).collect();
        let mut edges: Vec<(String, String)> = Vec::new();
        for (key, inputs) in parents {
            edges.extend(inputs.into_iter().map(|input| (input, key.clone())));
        }
        let graph = execution_graph(nodes.clone(), edges, ([], []), nodes);
        let outcomes = Outcomes::for_graph(&graph);
        Self { graph, outcomes }
    }

    fn record(&mut self, key: &str, status: &str) -> pyo3::PyResult<()> {
        let outcome = match status {
            "success" => Outcome::Succeeded,
            "failed" => Outcome::Failed,
            "hard" => Outcome::NotRun,
            "soft" => Outcome::Kept,
            _ => {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "Unknown node outcome",
                ));
            }
        };
        (self.outcomes, _) = record_outcome(
            &self.graph,
            std::mem::take(&mut self.outcomes),
            key,
            outcome,
        );
        Ok(())
    }

    fn skip_node(&self, key: &str) -> Option<(String, &'static str, String)> {
        match verdict(&self.graph, &self.outcomes, key) {
            Verdict::Run => None,
            Verdict::Keep { root } => Some((skip_reason(&root, SkipCause::NotRun), "soft", root)),
            Verdict::Skip { root, cause } => Some((skip_reason(&root, cause), "hard", root)),
        }
    }
}
