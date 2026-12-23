//! Who gets in without signing in; `None` for a loopback-only session.

use std::net::SocketAddr;

use dagnet_server::api::models::DevelopmentScope;

/// Who gets in without signing in; `None` for a loopback-only session.
pub fn exposure(address: SocketAddr, scope: &DevelopmentScope) -> Option<String> {
    let listener: Option<String> = (!address.ip().is_loopback()).then(|| address.to_string());
    let reached: Vec<String> = listener
        .into_iter()
        .chain(scope.allowed_hosts.iter().cloned())
        .collect();
    (!reached.is_empty()).then(|| {
        format!(
            "anyone who can reach {} has full, sign-in-free access with your credentials",
            reached.join(" or ")
        )
    })
}
