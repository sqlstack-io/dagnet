use dagnet_store::store::errors::ControlError;

pub fn missing_store(target: &str) -> ControlError {
    ControlError::Invalid(format!(
        "Target {target} does not accept uploads. Set artifact_store under [targets.{target}] in server.toml."
    ))
}
