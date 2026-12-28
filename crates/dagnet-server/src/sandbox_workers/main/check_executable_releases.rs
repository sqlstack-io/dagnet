use crate::sandbox_workers::constants::VERSION_CHECK_TIMEOUT;

use crate::sandbox_workers::models::SandboxWorkers;
use dagnet_store::store::errors::ControlError;
/// Each local sandbox worker's executable runs this server's release, so its task processes are never refused mid-run; Docker sandbox workers' executables are in images, which publication checks.
pub async fn check_executable_releases(
    configuration: &SandboxWorkers,
    (product, prefix, server): (&str, &str, &str),
) -> Result<(), ControlError> {
    for sandbox_worker in &configuration.local {
        let path = sandbox_worker.executable.display();
        let output = tokio::time::timeout(
            VERSION_CHECK_TIMEOUT,
            tokio::process::Command::new(&sandbox_worker.executable)
                .arg("--version")
                .kill_on_drop(true)
                .output(),
        )
        .await
        .map_err(|_| {
            ControlError::Invalid(format!(
                "local sandbox worker executable {path} didn't name its {product} version within {}s",
                VERSION_CHECK_TIMEOUT.as_secs()
            ))
        })??;
        let shown = String::from_utf8_lossy(&output.stdout);
        let version: &str = shown
            .lines()
            .next()
            .and_then(|line| line.trim().strip_prefix(prefix))
            .unwrap_or_default();
        if !output.status.success() || version != server {
            return Err(ControlError::Invalid(format!(
                "local sandbox worker executable {path} runs {} and the server runs {product} {server}; point the sandbox worker at the same {product} version",
                if version.is_empty() {
                    format!("an unknown {product} version")
                } else {
                    format!("{product} {version}")
                }
            )));
        }
    }
    Ok(())
}
