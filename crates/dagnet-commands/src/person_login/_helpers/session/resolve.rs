//! Resolve the CLI endpoint without importing project code or reading its environment file.
use crate::argv::main::{flag::flag, text::text};
use crate::argv::models::Namespace;
use crate::person_login::models::LoginHost;
use dagnet_server::api::main::transport::parse_origin_with::parse_origin_with;
use std::io::Error;

pub(crate) fn origin(host: LoginHost, namespace: &Namespace) -> Result<String, Error> {
    let variable = format!("{}_CONTROL_SERVER", host.product.to_ascii_uppercase());
    let explicit = match text(namespace, "login_server") {
        Some(server) => Some(server),
        None => match std::env::var(&variable) {
            Ok(value) if !value.trim().is_empty() => Some(value),
            Err(std::env::VarError::NotUnicode(_)) => {
                return Err(Error::other(format!("{variable} must be text")));
            }
            _ => None,
        },
    };
    if let Some(server) = &explicit {
        let parsed = parse_origin_with(server, "CLI", true).map_err(Error::other)?;
        if parsed.starts_with("https://") {
            return Ok(parsed);
        }
    }
    let filename = format!("{}_project.toml", host.product.to_ascii_lowercase());
    let cwd = std::env::current_dir()?;
    let mut project = None;
    for parent in cwd.ancestors() {
        let path = parent.join(&filename);
        if path.try_exists()? {
            project = Some(
                std::fs::read_to_string(path)?
                    .parse::<toml::Table>()
                    .map_err(|_| Error::other(format!("could not read {filename}")))?,
            );
            break;
        }
    }
    let selected = text(namespace, "target");
    let target = selected
        .as_deref()
        .or_else(|| project.as_ref()?.get("default_target")?.as_str());
    let control =
        target.and_then(|name| project.as_ref()?.get("targets")?.get(name)?.get("control"));
    let configured = control
        .and_then(|c| c.get("server"))
        .or_else(|| project.as_ref()?.get("control")?.get("server"))
        .and_then(toml::Value::as_str);
    let server = explicit.as_deref().or(configured).ok_or_else(|| {
        Error::other(format!(
            "set --server, {variable}, or [targets.<name>.control] server in {filename}"
        ))
    })?;
    let origin = parse_origin_with(server, "CLI", true).map_err(Error::other)?;
    if origin.starts_with("http://") {
        if project.is_some() {
            if control
                .and_then(|c| c.get("allow_http_login"))
                .and_then(toml::Value::as_bool)
                != Some(true)
            {
                return Err(Error::other(
                    "plain-HTTP sign-in requires allow_http_login = true in [targets.<name>.control]",
                ));
            }
        } else if !flag(namespace, "allow_http_login") {
            return Err(Error::other(
                "plain-HTTP sign-in outside a project requires --allow-http-login",
            ));
        }
    }
    Ok(origin)
}
