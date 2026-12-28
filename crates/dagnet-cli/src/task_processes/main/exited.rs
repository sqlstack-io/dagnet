use crate::task_processes::models::TaskProcessExit;

/// How a task process's exit reads in the server log, after "Task process for run `<id>`".
pub fn exited(exit: TaskProcessExit) -> String {
    match exit {
        TaskProcessExit::Code(code) => format!("exited with code {code}"),
        TaskProcessExit::Absent => {
            "is gone: its container or process no longer exists, or its container never started"
                .into()
        }
    }
}
