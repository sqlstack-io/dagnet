//! Resolve the CLI endpoint without importing project code or reading its environment file.
use crate::argv::main::{flag::flag, text::text};
use crate::argv::models::{Namespace, Value};
use crate::person_login::models::LoginHost;

use std::io::Error;

fn project_config(
    filename: &str,
    args: &Namespace,
) -> Result<(Option<toml::Table>, Option<String>), Error> {
    let root = std::env::current_dir()?.join(text(args, "project_dir").unwrap_or_default());
    let root = root.canonicalize()?;
    let command = text(args, "command");
    for parent in root.ancestors() {
        let path = parent.join(filename);
        if path.try_exists()? {
            let content = std::fs::read_to_string(path)?;
            let local_name = filename.replace("_project.toml", "_local.toml");
            let local_path = parent.join(&local_name);
            let local = if matches!(
                command.as_deref(),
                Some("login" | "logout" | "runs" | "logs")
            ) && text(args, "target").is_none()
                && local_path.try_exists()?
            {
                Some(std::fs::read_to_string(local_path)?)
            } else {
                None
            };
            if filename == crate::person_login::constants::STANDALONE_PROJECT {
                dagnet_project::standalone::main::check_project::check_project(
                    &content,
                    local.as_deref(),
                )
                .map_err(Error::other)?;
            }
            let project = content
                .parse::<toml::Table>()
                .map_err(|_| Error::other(format!("could not read {filename}")))?;
            let local = local
                .as_deref()
                .map(str::parse::<toml::Table>)
                .transpose()
                .map_err(|_| Error::other(format!("could not read {local_name}")))?;
            let target = match local.as_ref().and_then(|table| table.get("target")) {
                None => None,
                Some(toml::Value::String(name)) if !name.trim().is_empty() => Some(name.clone()),
                Some(_) => return Err(Error::other(format!("invalid target in {local_name}"))),
            };
            if let Some(name) = &target
                && !local.iter().chain([&project]).any(|table| {
                    table
                        .get("targets")
                        .and_then(|targets| targets.get(name))
                        .is_some()
                })
            {
                return Err(Error::other(format!(
                    "unknown target in {local_name}: {name}"
                )));
            }
            return Ok((Some(project), target));
        }
        if command.as_deref() == Some("publish") {
            break;
        }
    }
    Ok((None, None))
}

fn setting(variable: &str, explicit: Option<String>) -> Result<Option<String>, Error> {
    if explicit.is_some() {
        return Ok(explicit);
    }
    match std::env::var(variable) {
        Ok(value) if !value.trim().is_empty() => Ok(Some(value)),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(Error::other(format!("{variable} must be text")))
        }
        _ => Ok(None),
    }
}

pub(crate) fn resolve(host: LoginHost, mut args: Namespace) -> Result<Namespace, Error> {
    let prefix = host.product.to_ascii_uppercase();
    let location_command = matches!(
        text(&args, "command").as_deref(),
        Some("location" | "location-worker" | "publish")
    );
    let (endpoint, id) = if location_command {
        ("location_server_url", "location_id")
    } else {
        ("login_server", "person_location")
    };
    let variable = format!("{prefix}_CONTROL_SERVER");
    let explicit = setting(&variable, text(&args, endpoint))?;
    let login = matches!(
        text(&args, "command").as_deref(),
        Some("login" | "logout") | None
    );
    if !login && explicit.is_none() {
        let credential = if text(&args, "location_command").as_deref() == Some("serve") {
            format!("{prefix}_LOCATION_TOKEN")
        } else {
            host.key_env.to_owned()
        };
        if std::env::var_os(&credential).is_some() {
            return Err(Error::other(format!(
                "{credential} requires an explicit --server or {variable}"
            )));
        }
    }
    if login && let Some(server) = explicit.as_ref().filter(|s| s.starts_with("https://")) {
        args.set(endpoint, Value::Str(server.clone()));
        return Ok(args);
    }
    let filename = format!("{}_project.toml", host.product.to_ascii_lowercase());
    let (project, local) = project_config(&filename, &args)?;
    let selected = text(&args, "target").or(local);
    let target = selected
        .as_deref()
        .or_else(|| project.as_ref()?.get("default_target")?.as_str());
    let control =
        target.and_then(|name| project.as_ref()?.get("targets")?.get(name)?.get("control"));
    let configured = |field: &str| project.as_ref()?.get("control")?.get(field)?.as_str();
    let server = explicit
        .as_deref()
        .or_else(|| configured("server"))
        .ok_or_else(|| {
            Error::other(format!(
                "set --server, {variable}, or {} in {filename}",
                host.server_key
            ))
        })?;
    args.set(endpoint, Value::Str(server.into()));
    if !login {
        let location_var = format!("{prefix}_CONTROL_LOCATION");
        let location = setting(&location_var, text(&args, id))?
            .or_else(|| configured("location").map(String::from))
            .ok_or_else(|| {
                Error::other(format!(
                    "set --location-id, {location_var}, or [control] location in {filename}"
                ))
            })?;
        args.set(id, Value::Str(location));
        args.set(
            "target",
            Value::Str(
                target
                    .ok_or_else(|| Error::other("set --target or default_target"))?
                    .into(),
            ),
        );
    }
    let allow = if project.is_some() {
        control
            .and_then(|c| c.get("allow_http_login"))
            .and_then(toml::Value::as_bool)
            == Some(true)
    } else {
        flag(&args, "allow_http_login")
    };
    args.set("allow_http_login", Value::Bool(allow));
    Ok(args)
}
