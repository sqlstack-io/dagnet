use crate::sandbox_workers::models::{LocalSandboxWorker, LocalSpawn};
use dagnet_process::ownership::main::{
    prepare_run_process::prepare_run_process, start_run_process::start_run_process,
};
use dagnet_store::store::errors::ControlError;
use std::process::Stdio;
use tokio::process::Command;
impl LocalSpawn {
    pub fn prepare(
        mut command: std::process::Command,
        claim: &dagnet_process::ownership::models::Claim<'_>,
    ) -> Result<Self, ControlError> {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let (command, ownership) = prepare_run_process(command, claim)?;
        let mut command = Command::from(command);
        command.kill_on_drop(true);
        Ok(LocalSpawn { command, ownership })
    }
}
impl LocalSandboxWorker {
    pub fn claim<'a>(
        &'a self,
        claim_id: uuid::Uuid,
        names: dagnet_process::ownership::models::RunProcessNames,
    ) -> dagnet_process::ownership::models::Claim<'a> {
        dagnet_process::ownership::models::Claim {
            project_dir: &self.project_dir,
            location_id: self.location_id,
            claim_id,
            names,
        }
    }
}

impl LocalSpawn {
    pub fn with_output(mut self, output: std::fs::File, capture: bool, placement: bool) -> Self {
        self.command.stdout(output);
        if placement {
            self.command.stdin(Stdio::piped());
        }
        if capture {
            self.command.stderr(Stdio::piped());
        }
        self
    }

    /// Keep the only job handle in the remote supervisor, never in the child.
    #[cfg(windows)]
    pub fn spawn_supervised(
        mut self,
    ) -> Result<
        (
            tokio::process::Child,
            dagnet_process::ownership::models::NodeJob,
        ),
        ControlError,
    > {
        let child = self.command.spawn()?;
        let pid = child
            .id()
            .ok_or_else(|| std::io::Error::other("run process exited before it was owned"))?;
        let job = dagnet_process::ownership::models::NodeJob::start(pid, 0, 0)?;
        Ok((child, job))
    }

    /// A child whose ownership could not be completed is killed before the error is returned.
    pub fn spawn(mut self) -> Result<tokio::process::Child, ControlError> {
        let mut child = self.command.spawn()?;
        if let Err(error) = child
            .id()
            .ok_or_else(|| std::io::Error::other("run process exited before it was owned"))
            .and_then(|id| start_run_process(self.ownership, id))
        {
            drop(child.start_kill());
            return Err(error.into());
        }
        Ok(child)
    }
}
