use crate::person_login::_helpers::session::credentials;
use crate::person_login::main::connect::connect;
use crate::person_login::main::resolve_origin::resolve_origin;
use crate::person_login::models::LoginHost;
use crate::person_login::models::{PersonClient, PersonCredential};
use std::path::Path;
/// Runs one request with the saved credential for `server`, failing when nobody is signed in.
pub fn with_person_session<T>(
    host: LoginHost,
    (server, ca, allow_http_login): (&str, Option<&Path>, bool),
    request: impl AsyncFnOnce(&PersonClient, &PersonCredential) -> Result<T, std::io::Error>,
) -> Result<T, std::io::Error> {
    let origin = resolve_origin(server, allow_http_login)?;
    let program = host.program;
    let credential = credentials::load(host, &origin)?
        .ok_or_else(|| std::io::Error::other(format!("not signed in; run {program} login")))?;
    credentials::warn_http(&origin);
    let client = connect(&origin, ca)?;
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(request(&client, &credential))
}
