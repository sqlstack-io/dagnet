use crate::argv::main::text::text;
use crate::argv::models::{Namespace, Value};
use dagnet_cli::server_config::models::ServerSection;
use dagnet_store::store::errors::ControlError;
use std::net::{IpAddr, SocketAddr};

/// Resolve the API listener from flags and server settings. A standalone scheduler has no listener.
pub fn control_address(
    namespace: &Namespace,
    standalone: bool,
    server: &ServerSection,
) -> Result<Option<SocketAddr>, ControlError> {
    if standalone {
        return Ok(None);
    }
    let host = match text(namespace, "control_host") {
        Some(host) => host
            .parse()
            .map_err(|_| ControlError::Invalid("--host must be an IP address".into()))?,
        None => server.host.unwrap_or(IpAddr::from([127, 0, 0, 1])),
    };
    let port = match namespace.get("control_port") {
        Some(Value::Int(value)) => value
            .parse::<u16>()
            .map_err(|_| ControlError::Invalid("--port must be between 0 and 65535".into()))?,
        _ => server.port.unwrap_or(8000),
    };
    Ok(Some(SocketAddr::new(host, port)))
}
