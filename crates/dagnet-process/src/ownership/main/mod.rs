//! The safe API: prepare and start an owned run process, then recover, observe and stop it.

pub mod prepare_run_process;
pub mod recover_run_process;
pub mod run_process_exited;
pub mod start_run_process;
pub mod stop_run_process;
#[cfg(target_os = "linux")]
pub mod stop_with_parent;
