use serde::de::DeserializeOwned;

/// Decode the host's server settings and include the file and line in parse errors.
pub fn read_server_config<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    let document =
        std::fs::read_to_string(path).map_err(|error| format!("could not read {path}: {error}"))?;
    toml::from_str(&document).map_err(|error: toml::de::Error| {
        let line = error
            .span()
            .map_or(1, |span| document[..span.start].matches('\n').count() + 1);
        let message = error.message().trim_end();
        let detail = if message.starts_with("unknown field `launchers`")
            && message.contains("`sandbox_workers`")
        {
            "launchers.local is now sandbox_workers.local; launchers.docker is now sandbox_workers.docker; max_workers is now max_task_processes"
        } else if message.starts_with("unknown field `max_workers`")
            && message.contains("`max_task_processes`")
        {
            "max_workers is now max_task_processes"
        } else {
            message
        };
        format!("{path} is not a valid server configuration at line {line}: {detail}")
    })
}
