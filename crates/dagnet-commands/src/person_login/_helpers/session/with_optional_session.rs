use crate::person_login::_helpers::session::credentials;
use crate::person_login::_helpers::session::plain_origin::plain_origin;
use crate::person_login::main::connect::connect;
use crate::person_login::models::LoginHost;
use crate::person_login::models::{PersonClient, PersonCredential};
use dagnet_server::api::main::transport::parse_origin_with::parse_origin_with;
use std::path::Path;
/// Runs one request with the saved credential for `server` when someone is signed in there, and without credentials otherwise, which a server opening anonymous republish takes over HTTP or HTTPS; an `https://` server that is no valid sign-in origin is refused as for a session.
pub(crate) fn with_optional_session<T>(
    host: LoginHost,
    (server, ca, allow_http): (&str, Option<&Path>, bool),
    request: impl AsyncFnOnce(&PersonClient, Option<&PersonCredential>) -> Result<T, std::io::Error>,
) -> Result<T, std::io::Error> {
    let saved: Option<(String, PersonCredential)> =
        match parse_origin_with(server, "CLI", allow_http) {
            Ok(origin) => credentials::load(host, &origin)?.map(|credential| (origin, credential)),
            Err(_) if server.starts_with("http://") => None,
            Err(error) => return Err(std::io::Error::other(error)),
        };
    let origin: String = match &saved {
        Some((origin, _)) => origin.clone(),
        None => plain_origin(server)?,
    };
    if saved.is_some() && origin.starts_with("http://") {
        drop(crate::terminal::main::write_output::write_output(&[(
            crate::argv::models::Stream::Stderr,
            "Warning: plain HTTP exposes your CLI session to anyone who can read network traffic.\n",
        )]));
    }
    let client = connect(&origin, ca)?;
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(request(
            &client,
            saved.as_ref().map(|(_, credential)| credential),
        ))
}
