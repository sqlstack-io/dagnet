//! An address this machine can connect to: loopback when listening on every interface.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

/// An address this machine can connect to: loopback when listening on every interface.
pub fn connect_address(address: SocketAddr) -> SocketAddr {
    let ip: IpAddr = match address.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => Ipv4Addr::LOCALHOST.into(),
        IpAddr::V6(ip) if ip.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    SocketAddr::new(ip, address.port())
}
