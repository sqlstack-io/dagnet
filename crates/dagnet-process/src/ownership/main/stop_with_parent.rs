//! A remote worker cannot recover a run after losing its supervisor.
use rustix::process::{Signal, getpid, getppid, set_parent_process_death_signal};
use std::os::unix::process::CommandExt;
use std::process::Command;

/// Arm the death signal before exec and close the race with an already dead parent.
#[allow(unsafe_code)]
pub fn stop_with_parent(command: &mut Command) {
    let parent = getpid();
    // SAFETY: only direct system calls and a static error are used between fork and exec.
    unsafe {
        command.pre_exec(move || {
            set_parent_process_death_signal(Some(Signal::KILL))?;
            if getppid() != Some(parent) {
                return Err(std::io::ErrorKind::BrokenPipe.into());
            }
            Ok(())
        });
    }
}
