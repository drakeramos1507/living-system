//! Network address classification.
//!
//! Scope is derived from the remote endpoint when one exists, otherwise from the
//! local bind address. Windows is not asked to resolve names or routes: the
//! label reflects address ranges only. Private ranges and link-local addresses
//! are treated as LAN, loopback as loopback, everything globally routable as
//! internet. A wildcard bind (0.0.0.0 / ::) is "unspecified" and is surfaced via
//! the separate listening activity flag.

use crate::model::{Activity, Endpoint, Scope};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub fn classify_scope(remote: Option<&Endpoint>, local: &Endpoint, activity: Activity) -> Scope {
    if let Some(remote) = remote {
        if !remote.is_unspecified() && remote.port != 0 {
            return scope_of_ip(&remote.address);
        }
    }
    let _ = activity;
    if local.is_loopback() {
        Scope::Loopback
    } else if local.is_unspecified() {
        Scope::Unspecified
    } else {
        scope_of_ip(&local.address)
    }
}

pub fn scope_of_ip(address: &str) -> Scope {
    match address.parse::<IpAddr>() {
        Ok(IpAddr::V4(value)) => scope_v4(value),
        Ok(IpAddr::V6(value)) => {
            if let Some(v4) = value.to_ipv4_mapped() {
                return scope_v4(v4);
            }
            scope_v6(value)
        }
        Err(_) => Scope::Unspecified,
    }
}

fn scope_v4(value: Ipv4Addr) -> Scope {
    let octets = value.octets();
    if value.is_loopback() {
        return Scope::Loopback;
    }
    if value.is_unspecified() {
        return Scope::Unspecified;
    }
    if value.is_multicast() || value.is_broadcast() {
        return Scope::Lan;
    }
    if octets[0] == 169 && octets[1] == 254 {
        return Scope::Lan;
    }
    if octets[0] == 10 {
        return Scope::Lan;
    }
    if octets[0] == 172 && (16..=31).contains(&octets[1]) {
        return Scope::Lan;
    }
    if octets[0] == 192 && octets[1] == 168 {
        return Scope::Lan;
    }
    // Carrier-grade NAT; not internet-routable, commonly used inside provider LANs.
    if octets[0] == 100 && (64..=127).contains(&octets[1]) {
        return Scope::Lan;
    }
    Scope::Internet
}

fn scope_v6(value: Ipv6Addr) -> Scope {
    if value.is_loopback() {
        return Scope::Loopback;
    }
    if value.is_unspecified() {
        return Scope::Unspecified;
    }
    let segments = value.segments();
    if value.is_multicast() {
        return Scope::Lan;
    }
    // fe80::/10 link-local
    if segments[0] & 0xFFC0 == 0xFE80 {
        return Scope::Lan;
    }
    // fc00::/7 unique local
    if segments[0] & 0xFE00 == 0xFC00 {
        return Scope::Lan;
    }
    // 2000::/3 global unicast
    if segments[0] & 0xE000 == 0x2000 {
        return Scope::Internet;
    }
    Scope::Unspecified
}

pub fn is_public_scope(scope: Scope) -> bool {
    matches!(scope, Scope::Internet)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv4_ranges() {
        assert_eq!(scope_of_ip("127.0.0.1"), Scope::Loopback);
        assert_eq!(scope_of_ip("10.1.2.3"), Scope::Lan);
        assert_eq!(scope_of_ip("172.16.0.1"), Scope::Lan);
        assert_eq!(scope_of_ip("172.32.0.1"), Scope::Internet);
        assert_eq!(scope_of_ip("192.168.0.10"), Scope::Lan);
        assert_eq!(scope_of_ip("169.254.10.10"), Scope::Lan);
        assert_eq!(scope_of_ip("100.64.0.1"), Scope::Lan);
        assert_eq!(scope_of_ip("8.8.8.8"), Scope::Internet);
        assert_eq!(scope_of_ip("0.0.0.0"), Scope::Unspecified);
    }

    #[test]
    fn ipv6_ranges() {
        assert_eq!(scope_of_ip("::1"), Scope::Loopback);
        assert_eq!(scope_of_ip("fe80::1"), Scope::Lan);
        assert_eq!(scope_of_ip("fd00::1"), Scope::Lan);
        assert_eq!(scope_of_ip("2606:4700:4700::1111"), Scope::Internet);
        assert_eq!(scope_of_ip("::ffff:192.168.1.1"), Scope::Lan);
        assert_eq!(scope_of_ip("::"), Scope::Unspecified);
    }

    #[test]
    fn remote_wins_over_local_bind() {
        let local = Endpoint::new("0.0.0.0", 5000);
        let remote = Endpoint::new("8.8.8.8", 443);
        assert_eq!(
            classify_scope(Some(&remote), &local, Activity::Active),
            Scope::Internet
        );
        assert_eq!(
            classify_scope(None, &local, Activity::Listening),
            Scope::Unspecified
        );
    }
}
