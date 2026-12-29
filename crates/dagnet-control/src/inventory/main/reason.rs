use crate::inventory::_helpers::placement::sharing_problem;
use serde_json::Value;

/// Explain a request already found to be unplaceable, including older snapshots.
pub fn reason(request: &Value) -> &'static str {
    if let Some(problem) = sharing_problem(request) {
        return problem;
    }
    if request["gpu"]
        .as_f64()
        .is_some_and(|gpu| gpu != gpu.trunc())
    {
        return "No single worker can meet this request. Fractional GPUs require sharing. If a worker has a GPU that cannot be shared, request gpu=1.";
    }
    "No single worker can meet this request. Check the worker's capacity and device selectors."
}
