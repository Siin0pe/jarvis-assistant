//! Linux: the kernel's route tables. A computer with no default route leads
//! nowhere.

use std::fs;

use crate::contract::NetworkReader;

/// A route that is in use, and one that refuses what it is given
/// (`linux/route.h`).
const RTF_UP: u32 = 0x1;
const RTF_REJECT: u32 = 0x200;

/// The system's network.
pub(crate) struct SystemNetwork;

impl NetworkReader for SystemNetwork {
    fn online(&self) -> Option<bool> {
        let ipv4 = fs::read_to_string("/proc/net/route").ok()?;
        // No IPv6 table where IPv6 is off.
        let ipv6 = fs::read_to_string("/proc/net/ipv6_route").unwrap_or_default();
        Some(default_ipv4(&ipv4) || default_ipv6(&ipv6))
    }
}

fn hex(field: &str) -> Option<u32> {
    u32::from_str_radix(field, 16).ok()
}

/// Whether a route with these flags is in use and lets through what it is
/// given: an « unreachable » or « prohibit » default does not.
fn leads_out(flags: u32) -> bool {
    flags & (RTF_UP | RTF_REJECT) == RTF_UP
}

/// Whether `/proc/net/route` holds a default route in use: interface,
/// destination, gateway, flags, refcnt, use, metric, mask.
fn default_ipv4(table: &str) -> bool {
    table.lines().any(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        matches!(
            fields[..],
            [_, "00000000", _, flags, _, _, _, "00000000", ..]
                if hex(flags).is_some_and(leads_out)
        )
    })
}

/// Whether `/proc/net/ipv6_route` holds a default route that leads out:
/// destination, prefix length, source, prefix length, next hop, metric,
/// refcnt, use, flags, interface. The kernel keeps a rejecting one on `lo`.
fn default_ipv6(table: &str) -> bool {
    table.lines().any(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        matches!(
            fields[..],
            [destination, "00", _, _, _, _, _, _, flags, interface]
                if interface != "lo"
                    && destination.bytes().all(|digit| digit == b'0')
                    && hex(flags).is_some_and(leads_out)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{default_ipv4, default_ipv6};

    const HEADER: &str = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\n";
    const LOCAL: &str = "eth0\t0000A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\n";

    #[test]
    fn a_default_ipv4_route_in_use_leads_out() {
        let route = "eth0\t00000000\t0100A8C0\t0003\t0\t0\t100\t00000000\n";
        assert!(default_ipv4(&format!("{HEADER}{LOCAL}{route}")));
        // The local network alone, a route taken down or rejecting, no table.
        assert!(!default_ipv4(&format!("{HEADER}{LOCAL}")));
        let down = route.replace("0003", "0002");
        assert!(!default_ipv4(&format!("{HEADER}{down}")));
        let rejecting = route.replace("0003", "0201");
        assert!(!default_ipv4(&format!("{HEADER}{rejecting}")));
        assert!(!default_ipv4(""));
    }

    #[test]
    fn a_default_ipv6_route_leads_out_but_the_rejecting_one_of_lo_does_not() {
        let zeros = "0".repeat(32);
        let line = |flags: &str, interface: &str| {
            format!(
                "{zeros} 00 {zeros} 00 {zeros} 00000400 00000001 00000000 {flags} {interface}\n"
            )
        };
        assert!(default_ipv6(&line("00000003", "eth0")));
        assert!(!default_ipv6(&line("00200200", "lo")));
        assert!(!default_ipv6(&line("00000201", "eth0")));
        let link_local = format!(
            "fe800000000000000000000000000000 40 {zeros} 00 {zeros} 00000100 00000001 00000000 00000001 eth0\n"
        );
        assert!(!default_ipv6(&link_local));
    }
}
