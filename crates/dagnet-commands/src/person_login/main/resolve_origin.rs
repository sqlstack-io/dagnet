//! Resolve the CLI endpoint without importing project code or reading its environment file.
use dagnet_server::api::main::transport::parse_origin_with::parse_origin_with;
use std::io::Error;

pub fn resolve_origin(server: &str, allow_http_login: bool) -> Result<String, Error> {
    let origin = parse_origin_with(server, "CLI", true).map_err(Error::other)?;
    if origin.starts_with("http://") && !allow_http_login {
        return Err(Error::other(
            "plain-HTTP sign-in requires allow_http_login = true in [targets.<name>.control]; outside a project it requires --allow-http-login",
        ));
    }
    Ok(origin)
}
