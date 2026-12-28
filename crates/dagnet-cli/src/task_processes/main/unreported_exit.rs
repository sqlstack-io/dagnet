use crate::task_processes::models::TaskProcessExit;

/// Why a task process's run ended when the task process stopped without reporting its result.
pub fn unreported_exit(exit: Option<TaskProcessExit>) -> String {
    match exit {
        Some(TaskProcessExit::Code(code)) => {
            format!("the task process exited with code {code} without reporting a result")
        }
        _ => "the task process stopped without reporting a result".into(),
    }
}
