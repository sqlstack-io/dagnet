use crate::run_processes::models::RunProcessExit;

/// Why a run process's run ended when the run process stopped without reporting its result.
pub fn unreported_exit(exit: Option<RunProcessExit>) -> String {
    match exit {
        Some(RunProcessExit::Code(code)) => {
            format!("the run process exited with code {code} without reporting a result")
        }
        _ => "the run process stopped without reporting a result".into(),
    }
}
