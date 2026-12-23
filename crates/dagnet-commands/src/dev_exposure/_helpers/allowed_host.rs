//! One `--allow-host` value as `name` or `name:port`.

use std::net::Ipv6Addr;

use dagnet_store::store::errors::ControlError;

/// One `--allow-host` value as `name` or `name:port`.
pub(crate) fn allowed_host(value: &str) -> Result<String, ControlError> {
    let refused = || {
        ControlError::Invalid(format!(
            "--allow-host {value:?} must be a name or IP address, optionally with :port, without \
             a scheme, path or wildcard"
        ))
    };
    let entry: String = value.to_ascii_lowercase();
    if let Ok(ip) = entry.parse::<Ipv6Addr>() {
        return Ok(format!("[{ip}]"));
    }
    let (name, port): (&str, Option<&str>) = match entry.rsplit_once(':') {
        Some((name, port)) if !port.ends_with(']') => (name, Some(port)),
        _ => (&entry, None),
    };
    if let Some(port) = port {
        let _: std::num::NonZeroU16 = port.parse().map_err(|_| refused())?;
    }
    if let Some(address) = name
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        let _: Ipv6Addr = address.parse().map_err(|_| refused())?;
    } else if name.is_empty()
        || !name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "-._".contains(letter))
    {
        return Err(refused());
    }
    Ok(entry)
}
