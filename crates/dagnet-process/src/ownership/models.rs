//! A claim's identity and the ownership the launching and recovering schedulers hold for it.

use std::path::Path;

use uuid::Uuid;

/// A node's private Windows job. The supervisor owns the only job handle.
#[cfg(windows)]
#[derive(Debug)]
pub struct NodeJob {
    pub(crate) job: std::os::windows::io::OwnedHandle,
    pub(crate) port: std::os::windows::io::OwnedHandle,
}

/// A host's run process names: the claim variable, the Windows job name prefix and the lock directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunProcessNames {
    pub claim_env: &'static str,
    pub job_prefix: &'static str,
    pub lock_directory: &'static str,
}

/// The project directory holds Unix claim locks; the location makes Windows job names installation-specific.
#[derive(Clone, Copy, Debug)]
pub struct Claim<'a> {
    pub project_dir: &'a Path,
    pub location_id: Uuid,
    pub claim_id: Uuid,
    pub names: RunProcessNames,
}

/// Ownership prepared for a run process command that has not started yet.
#[derive(Debug)]
pub struct PendingOwnership {
    #[cfg(windows)]
    pub(crate) job: std::os::windows::io::OwnedHandle,
}

/// A restarted scheduler's proof of a run process that may still be running.
#[cfg(unix)]
#[derive(Debug)]
pub struct RecoveredOwnership {
    pub(crate) lock: std::fs::File,
    pub(crate) claim_id: Uuid,
    pub(crate) claim_env: &'static str,
}

/// A restarted scheduler's proof of a run process that may still be running.
#[cfg(windows)]
#[derive(Debug)]
pub struct RecoveredOwnership {
    pub(crate) job: Option<std::os::windows::io::OwnedHandle>,
}

/// libproc's `proc_fileinfo`, the fixed prefix of every per-descriptor record.
#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct ProcFileInfo {
    pub(crate) open_flags: u32,
    pub(crate) status: u32,
    pub(crate) offset: i64,
    pub(crate) kind: i32,
    pub(crate) guard_flags: u32,
}

/// libproc's `vnode_fdinfowithpath`: the vnode a descriptor currently refers to.
#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct VnodeDescriptor {
    pub(crate) file: ProcFileInfo,
    pub(crate) vnode: libc::vnode_info_path,
}
