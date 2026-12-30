use crate::run_processes::models::RunProcessExit;

/// How a run process's exit reads in the server log, after "Run process for run `<id>`".
pub fn exited(exit: RunProcessExit) -> String {
    match exit {
        RunProcessExit::Code(code) => format!("exited with code {code}"),
        RunProcessExit::Absent => {
            "is gone: its container or process no longer exists, or its container never started"
                .into()
        }
    }
}
