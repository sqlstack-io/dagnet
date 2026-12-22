//! Resolve the CLI endpoint without importing project code or reading its environment file.
use crate::argv::main::{flag::flag, text::text};
use crate::argv::models::Namespace;
use crate::person_login::models::LoginHost;
use dagnet_server::api::main::transport::parse_origin_with::parse_origin_with;
use std::io::Error;

pub fn resolve_origin(host: LoginHost, namespace: &Namespace) -> Result<String, Error> {
    let args =
        crate::person_login::main::resolve_control::resolve_control(host, namespace.clone())?;
    let server = text(&args, "login_server").unwrap_or_default();
    let origin = parse_origin_with(&server, "CLI", true).map_err(Error::other)?;
    if origin.starts_with("http://") && !flag(&args, "allow_http_login") {
        return Err(Error::other(if flag(&args, "in_project") {
            "plain-HTTP sign-in requires allow_http_login = true in [targets.<name>.control]"
        } else {
            "plain-HTTP sign-in outside a project requires --allow-http-login"
        }));
    }
    Ok(origin)
}
