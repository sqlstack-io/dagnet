use std::collections::BTreeSet;

use uuid::Uuid;
/// The Recall invocations of one run and the nodes it selected.
#[derive(Debug)]
pub struct RunRecallScope {
    pub(crate) run_id: Option<Uuid>,
    pub(crate) namespaces: Vec<String>,
    pub(crate) selection: BTreeSet<String>,
}

impl RunRecallScope {
    /// The run, when the scope was read for one.
    pub const fn run_id(&self) -> Option<Uuid> {
        self.run_id
    }

    /// The run's scheduler and task process invocations; a task process's nested ones share its name as a prefix.
    pub fn namespaces(&self) -> &[String] {
        &self.namespaces
    }

    /// A run's invocations, for reads that authorize nothing by node.
    pub const fn of_invocations(namespaces: Vec<String>) -> Self {
        Self {
            run_id: None,
            namespaces,
            selection: BTreeSet::new(),
        }
    }
}
