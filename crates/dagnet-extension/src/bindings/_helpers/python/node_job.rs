//! Keep the Windows job alive until the node supervisor has read its outcome.
use pyo3::{PyResult, pyclass, pymethods};

#[pyclass(module = "dagnet._native")]
pub(crate) struct NodeJob(dagnet_process::ownership::models::NodeJob);

#[pymethods]
impl NodeJob {
    #[new]
    fn new(pid: u32, affinity: usize, memory: usize) -> PyResult<Self> {
        Ok(Self(dagnet_process::ownership::models::NodeJob::start(
            pid, affinity, memory,
        )?))
    }

    fn memory_failure(&self) -> PyResult<Option<usize>> {
        Ok(self.0.memory_failure()?)
    }

    fn stop(&self, py: pyo3::Python<'_>) -> PyResult<()> {
        Ok(py.detach(|| self.0.stop())?)
    }
}
