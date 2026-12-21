//! Place this short-lived task and all its descendants in one private job.

pub fn limit_task(memory_bytes: usize) -> std::io::Result<()> {
    crate::ownership::_helpers::windows::limit_task(memory_bytes)
}
