//! NetworkManager: the kind of the primary connection, how many other VPNs
//! are active, connectivity. No name is read: the bar shows icons only.
//!
//! Never:
//! - read a connection's name, uuid or address: the module draws icons and a count, so nothing
//!   that names a network is kept here (the Wi-Fi detail reads SSIDs, in `wifi.rs`, only while the
//!   panel is open);
//! - act: `nmcli` does that, from the quick panel, through the executor.
//!
//! See: docs/features/bar.md (the network module), docs/features/quick-settings.md.

use crate::wire::bus::Bus;

use crate::wire::names::NM;

use crate::wire::outage::optional;
use alpheus_sources::network::link::Link;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::reach::Reach;
use std::io;

pub const PATH: &str = "/org/freedesktop/NetworkManager";
pub const INTERFACE: &str = "org.freedesktop.NetworkManager";
pub const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
/// NMActiveConnectionState: activated.
const ACTIVATED: i64 = 2;
/// NMConnectivityState: portal, limited.
const PORTAL: i64 = 2;
const LIMITED: i64 = 3;
/// The longest check URI kept: a longer one is not what NetworkManager ships.
const MAX_URI: usize = 512;

/// The check URI the login page is reached from: plain `http://` (a portal cannot answer TLS for
/// another host), ASCII with no space or control character, bounded.
fn check_uri(raw: Option<&str>) -> Option<Box<str>> {
    let uri = raw?;
    let ok = uri.starts_with("http://") && uri.len() <= MAX_URI && uri.bytes().all(|b| b.is_ascii_graphic());
    ok.then(|| uri.into())
}

/// None: not shown (loopback).
fn link(kind: &str, vpn: bool) -> Option<Link> {
    if vpn {
        return Some(Link::Vpn);
    }
    match kind {
        "802-11-wireless" => Some(Link::Wifi),
        "802-3-ethernet" => Some(Link::Ethernet),
        // WireGuard tunnels have Vpn = false (survey).
        "vpn" | "wireguard" => Some(Link::Vpn),
        "loopback" => None,
        _ => Some(Link::Other),
    }
}

pub fn read(bus: &mut dyn Bus) -> io::Result<NetState> {
    // Every call below goes to NetworkManager's unique name: if it stops
    // meanwhile, the call fails instead of starting it again.
    let Some(nm) = bus.owner(NM)? else { return Ok(NetState::Absent) };
    let root = bus.get_all(&nm, PATH, INTERFACE)?;
    let primary = root.path("PrimaryConnection").map(String::from);
    let connectivity = root.int("Connectivity").unwrap_or(0);
    let reach = match connectivity {
        PORTAL => Reach::Portal { uri: check_uri(root.str("ConnectivityCheckUri")) },
        LIMITED => Reach::Limited,
        _ => Reach::Full,
    };
    let mut online = None;
    let mut vpns = 0;
    for path in root.paths("ActiveConnections") {
        let Some(a) = optional(bus.get_all(&nm, path, ACTIVE))? else { continue };
        if a.int("State") != Some(ACTIVATED) {
            continue;
        }
        let Some(kind) = link(a.str("Type").unwrap_or(""), a.bool("Vpn").unwrap_or(false)) else { continue };
        if primary.as_deref() == Some(path.as_str()) {
            online = Some(kind);
        } else if kind == Link::Vpn {
            vpns += 1;
        }
    }
    Ok(match online {
        Some(link) => NetState::Online { link, vpns, reach, connectivity: connectivity.clamp(0, 4) as u8 },
        None => NetState::Offline,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::fake_bus::FakeBus;
    use crate::wire::prop::Prop;

    const AC: &str = "/org/freedesktop/NetworkManager/ActiveConnection";

    fn primary(bus: &mut FakeBus, n: u32) {
        bus.props_mut(PATH, INTERFACE).0.insert("PrimaryConnection".into(), Prop::Path(format!("{AC}/{n}")));
    }

    #[test]
    fn the_workstation_ethernet_primary_and_two_vpns() {
        let mut bus = FakeBus::workstation();
        assert_eq!(read(&mut bus).unwrap(), NetState::Online { link: Link::Ethernet, vpns: 2, reach: Reach::Full, connectivity: 4 });
    }

    #[test]
    fn wifi_primary_and_no_name_read() {
        let mut bus = FakeBus::workstation();
        primary(&mut bus, 9);
        assert_eq!(read(&mut bus).unwrap(), NetState::Online { link: Link::Wifi, vpns: 2, reach: Reach::Full, connectivity: 4 });
        assert!(bus.calls.iter().all(|c| !c.contains("AccessPoint")), "icons only: the access point is never read: {:?}", bus.calls);
    }

    #[test]
    fn a_vpn_as_primary_and_the_other_vpns() {
        let mut bus = FakeBus::workstation();
        primary(&mut bus, 3);
        assert_eq!(read(&mut bus).unwrap(), NetState::Online { link: Link::Vpn, vpns: 1, reach: Reach::Full, connectivity: 4 });
    }

    #[test]
    fn limited_connectivity_offline_and_vanishing_connections() {
        let mut bus = FakeBus::workstation();
        bus.props_mut(PATH, INTERFACE).0.insert("Connectivity".into(), Prop::Int(3));
        assert!(matches!(read(&mut bus).unwrap(), NetState::Online { reach: Reach::Limited, .. }));
        bus.props.remove(&(format!("{AC}/2"), ACTIVE.to_string()));
        let NetState::Online { vpns, .. } = read(&mut bus).unwrap() else { panic!("online") };
        assert_eq!(vpns, 1, "a connection gone between two reads is skipped");
        bus.props_mut(PATH, INTERFACE).0.insert("PrimaryConnection".into(), Prop::Path("/".into()));
        assert_eq!(read(&mut bus).unwrap(), NetState::Offline);
    }

    #[test]
    fn networkmanager_absent_only_asks_who_owns_the_name() {
        let mut bus = FakeBus::empty();
        assert_eq!(read(&mut bus).unwrap(), NetState::Absent);
        assert_eq!(bus.calls, ["GetNameOwner org.freedesktop.NetworkManager"]);
    }

    #[test]
    fn an_outage_is_an_error() {
        let mut bus = FakeBus::workstation();
        bus.failing.insert(PATH.into());
        assert_eq!(read(&mut bus).unwrap_err().kind(), io::ErrorKind::Other, "the root object");
        let mut bus = FakeBus::workstation();
        bus.failing.insert(format!("{AC}/2"));
        assert_eq!(read(&mut bus).unwrap_err().kind(), io::ErrorKind::Other, "an active connection: a timeout is not a connection gone");
    }

    fn connectivity(bus: &mut FakeBus, c: i64, uri: Option<&str>) -> NetState {
        let props = &mut bus.props_mut(PATH, INTERFACE).0;
        props.insert("Connectivity".into(), Prop::Int(c));
        match uri {
            Some(u) => props.insert("ConnectivityCheckUri".into(), Prop::Str(u.into())),
            None => props.remove("ConnectivityCheckUri"),
        };
        read(bus).unwrap()
    }

    fn portal(uri: &str) -> Reach {
        Reach::Portal { uri: Some(uri.into()) }
    }

    #[test]
    fn connectivity_maps_to_reach() {
        let uri = "http://check.example/test";
        for (c, want) in [(0, Reach::Full), (1, Reach::Full), (2, portal(uri)), (3, Reach::Limited), (4, Reach::Full)] {
            let mut bus = FakeBus::workstation();
            let NetState::Online { reach, connectivity: raw, .. } = connectivity(&mut bus, c, Some(uri)) else { panic!("online") };
            assert_eq!((reach, i64::from(raw)), (want, c), "connectivity {c}");
        }
    }

    #[test]
    fn the_check_uri_is_read_only_in_portal_state() {
        let uri = "http://check.example/test";
        let mut bus = FakeBus::workstation();
        assert!(matches!(connectivity(&mut bus, 3, Some(uri)), NetState::Online { reach: Reach::Limited, .. }));
        assert!(matches!(connectivity(&mut bus, 2, Some(uri)), NetState::Online { reach, .. } if reach == portal(uri)));
        assert!(matches!(connectivity(&mut bus, 2, None), NetState::Online { reach: Reach::Portal { uri: None }, .. }));
    }

    #[test]
    fn a_bad_check_uri_is_dropped() {
        let long = |n: usize| format!("http://{}", "a".repeat(n - 7));
        let bad = ["https://check.example/", "http://a b/", "http://\u{e9}.example/", "http://a\u{7}b/", "http://a\tb/"];
        let too_long = long(513);
        for uri in bad.iter().copied().chain([too_long.as_str()]) {
            let mut bus = FakeBus::workstation();
            assert!(
                matches!(connectivity(&mut bus, 2, Some(uri)), NetState::Online { reach: Reach::Portal { uri: None }, .. }),
                "{uri:?} is dropped"
            );
        }
        let ok = long(512);
        let mut bus = FakeBus::workstation();
        assert!(
            matches!(connectivity(&mut bus, 2, Some(&ok)), NetState::Online { reach, .. } if reach == portal(&ok)),
            "512 bytes are kept"
        );
    }
}
