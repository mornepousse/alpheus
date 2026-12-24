//! `Subnet`, the local network a scan sweeps.

use alpheus_sources::resources::reader::net::default_route;

/// The widest net a sweep takes, and the narrowest (a /32 is one host).
const WIDEST: u32 = 16;
const NARROWEST: u32 = 30;

/// Where the host discovery's subnet comes from.
pub trait Subnet {
    /// The IPv4 net of the default route's interface, as `a.b.c.0/n`; None without one.
    fn default_v4(&self) -> Option<String>;
}

/// The net of the default route's interface in `/proc/net/route` text: among that interface's
/// connected lines (a destination and a mask, no gateway, up), the lowest metric, link-local
/// (169.254/16) left out. Addresses are the kernel's native-order words printed in hex, so their
/// network-order bytes are the word's native bytes, on either byte order.
pub fn subnet_from_route(route: &str) -> Option<String> {
    let iface = default_route(route)?;
    route
        .lines()
        .skip(1)
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let (name, dest, gateway, flags) = (f.next()?, f.next()?, f.next()?, f.next()?);
            let metric = f.nth(2)?.parse::<u32>().ok()?;
            let mask = f.next()?;
            let up = u32::from_str_radix(flags, 16).ok()? & 1 != 0;
            if name != iface || !up || gateway != "00000000" {
                return None;
            }
            let [a, b, c, d] = u32::from_str_radix(dest, 16).ok()?.to_ne_bytes();
            let mask = u32::from_be_bytes(u32::from_str_radix(mask, 16).ok()?.to_ne_bytes());
            let prefix = mask.leading_ones();
            // A contiguous mask: its ones, then its zeros.
            if mask == 0 || prefix + mask.trailing_zeros() != 32 || !(WIDEST..=NARROWEST).contains(&prefix) || [a, b] == [169, 254] {
                return None;
            }
            Some((metric, format!("{a}.{b}.{c}.{d}/{prefix}")))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, net)| net)
}
