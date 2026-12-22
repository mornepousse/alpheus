use super::*;
use crate::sources::dbus::fake::FakeBus;
use crate::sources::dbus::network::{ACTIVE, PATH};
use crate::sources::dbus::props::Prop;
use crate::sources::dbus::wifi::ACCESS_POINT;

const AC: &str = "/org/freedesktop/NetworkManager/ActiveConnection";
const AP: &str = "/org/freedesktop/NetworkManager/AccessPoint";

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// The recorded workstation with its Wi-Fi (active connection 9) on `ssid`.
fn on(ssid: &str) -> FakeBus {
    let mut bus = FakeBus::workstation();
    bus.with_wifi();
    bus.props_mut(&format!("{AP}/10"), ACCESS_POINT).0.insert("Ssid".into(), Prop::Bytes(ssid.as_bytes().to_vec()));
    bus
}

#[test]
fn trusted_wifi_is_trusted() {
    let mut bus = on("Maison-Test");
    assert_eq!(read(&mut bus, &names(&["Cafe-Libre", "Maison-Test"])).unwrap(), Some(Uplink::Wifi { id: 9, trusted: true }));
}

#[test]
fn untrusted_wifi_is_not() {
    let mut bus = on("Cafe-Libre");
    assert_eq!(read(&mut bus, &names(&["Maison-Test"])).unwrap(), Some(Uplink::Wifi { id: 9, trusted: false }));
    assert_eq!(read(&mut bus, &[]).unwrap(), Some(Uplink::Wifi { id: 9, trusted: false }), "an empty list trusts nothing");
}

#[test]
fn the_case_matters() {
    let mut bus = on("maison-test");
    assert_eq!(read(&mut bus, &names(&["Maison-Test"])).unwrap(), Some(Uplink::Wifi { id: 9, trusted: false }));
}

#[test]
fn wifi_wins_over_ethernet() {
    // The workstation has both activated (10 is the cable, primary).
    let mut bus = on("Cafe-Libre");
    assert_eq!(read(&mut bus, &names(&["Maison-Test"])).unwrap(), Some(Uplink::Wifi { id: 9, trusted: false }));
}

#[test]
fn ethernet_alone() {
    let mut bus = on("Cafe-Libre");
    bus.props.remove(&(format!("{AC}/9"), ACTIVE.to_string()));
    assert_eq!(read(&mut bus, &[]).unwrap(), Some(Uplink::Ethernet { id: 10 }));
}

#[test]
fn vpn_only_is_offline() {
    let mut bus = on("Cafe-Libre");
    bus.props.remove(&(format!("{AC}/9"), ACTIVE.to_string()));
    bus.props.remove(&(format!("{AC}/10"), ACTIVE.to_string()));
    assert_eq!(read(&mut bus, &[]).unwrap(), Some(Uplink::Offline), "two WireGuard tunnels left");
}

#[test]
fn a_connection_not_activated_does_not_count() {
    let mut bus = on("Cafe-Libre");
    bus.props_mut(&format!("{AC}/9"), ACTIVE).0.insert("State".into(), Prop::Int(1));
    assert_eq!(read(&mut bus, &[]).unwrap(), Some(Uplink::Ethernet { id: 10 }));
}

#[test]
fn no_networkmanager_is_offline() {
    let mut bus = FakeBus::empty();
    assert_eq!(read(&mut bus, &names(&["Maison-Test"])).unwrap(), Some(Uplink::Offline));
    assert_eq!(bus.calls, ["GetNameOwner org.freedesktop.NetworkManager"]);
}

#[test]
fn the_id_is_the_active_connection_number() {
    let mut bus = on("Maison-Test");
    let (from, to) = (format!("{AC}/9"), format!("{AC}/42"));
    let props = bus.props.remove(&(from.clone(), ACTIVE.to_string())).unwrap();
    bus.props.insert((to.clone(), ACTIVE.to_string()), props);
    let root = bus.props_mut(PATH, "org.freedesktop.NetworkManager");
    let Some(Prop::Paths(paths)) = root.0.get_mut("ActiveConnections") else { panic!("recorded") };
    paths.iter_mut().filter(|p| **p == from).for_each(|p| *p = to.clone());
    assert_eq!(read(&mut bus, &names(&["Maison-Test"])).unwrap(), Some(Uplink::Wifi { id: 42, trusted: true }));
}

#[test]
fn an_access_point_that_cannot_be_read_gives_no_verdict() {
    let mut bus = on("Maison-Test");
    bus.props.remove(&(format!("{AP}/10"), ACCESS_POINT.to_string()));
    assert_eq!(read(&mut bus, &names(&["Maison-Test"])).unwrap(), None, "neither trusted nor untrusted: judged at the next signal");
    bus.props_mut(&format!("{AC}/9"), ACTIVE).0.remove("SpecificObject");
    assert_eq!(read(&mut bus, &[]).unwrap(), None, "no access point named");
}

#[test]
fn an_outage_is_an_error() {
    let mut bus = on("Maison-Test");
    bus.failing.insert(format!("{AP}/10"));
    assert_eq!(read(&mut bus, &[]).unwrap_err().kind(), io::ErrorKind::Other, "a timeout is not an access point gone");
}

mod session {
    use super::*;
    use crate::sources::dbus::fake::signal;
    use crate::sources::dbus::tap::UnitsTap;
    use crate::sources::dbus::{Domain, DomainLog, PROPERTIES, SessionOptions, SystemState, messages, session};
    use crate::state::Msg;
    use std::collections::VecDeque;

    /// A session over the network domain until the script ends, every publication accepted.
    fn over(bus: &mut FakeBus, trusted: Option<&[String]>) -> Vec<SystemState> {
        let mut seen = Vec::new();
        let (wifi, bt, vpn) = (bus.tap.clone(), bus.bt_tap.clone(), bus.vpn_tap.clone());
        let log = &mut DomainLog::default();
        let opts = SessionOptions { trusted: trusted.map(Trusted::new), ..SessionOptions::default() };
        let _ = session(
            bus,
            &[Domain::Network],
            log,
            &wifi,
            &bt,
            &vpn,
            &UnitsTap::default(),
            opts,
            &mut |s| {
                seen.push(s);
                true
            },
            &mut || true,
            None,
        );
        seen
    }

    fn cafe(bus: &mut FakeBus) {
        bus.props_mut(&format!("{AP}/10"), ACCESS_POINT).0.insert("Ssid".into(), Prop::Bytes(b"Cafe-Libre".to_vec()));
    }

    #[test]
    fn no_trusted_list_no_read() {
        let mut bus = on("Maison-Test");
        bus.script = VecDeque::from([(signal(PATH, PROPERTIES, "PropertiesChanged", None), cafe as fn(&mut FakeBus))]);
        let states = over(&mut bus, None);
        assert!(!states.is_empty());
        assert!(states.iter().all(|s| s.uplink.is_none()), "nothing read, nothing published");
        assert!(states.into_iter().flat_map(|s| messages(Some(s))).all(|m| !matches!(m, Msg::Uplink(_))), "no Msg::Uplink without the key");
        assert!(bus.calls.iter().all(|c| !c.contains("AccessPoint")), "the access point is never read: {:?}", bus.calls);
    }

    #[test]
    fn the_uplink_is_read_at_the_start_and_at_each_network_signal() {
        let mut bus = on("Maison-Test");
        bus.script = VecDeque::from([(signal(PATH, PROPERTIES, "PropertiesChanged", None), cafe as fn(&mut FakeBus))]);
        let trusted = names(&["Maison-Test"]);
        let states = over(&mut bus, Some(&trusted));
        let read: Vec<_> = states.iter().map(|s| s.uplink).collect();
        assert_eq!(read, [Some(Uplink::Wifi { id: 9, trusted: true }), Some(Uplink::Wifi { id: 9, trusted: false })]);
        let last = messages(states.last().cloned()).last();
        assert_eq!(last, Some(Msg::Uplink(Uplink::Wifi { id: 9, trusted: false })), "the uplink rides last");
    }

    #[test]
    fn an_unreadable_access_point_publishes_no_uplink() {
        let mut bus = on("Maison-Test");
        bus.props.remove(&(format!("{AP}/10"), ACCESS_POINT.to_string()));
        let trusted = names(&["Maison-Test"]);
        let states = over(&mut bus, Some(&trusted));
        assert!(states.iter().all(|s| s.uplink.is_none()));
        assert!(
            states.into_iter().flat_map(|s| messages(Some(s))).all(|m| !matches!(m, Msg::Uplink(_))),
            "no message, the machine keeps the last verdict"
        );
    }
}

#[test]
fn the_options_carry_the_list_only_with_the_key() {
    use alpheus_config::config::BarConfig;

    use crate::features::auto::ShieldAuto;
    use crate::sources::dbus::{SessionOptions, Trusted};
    let mut config = BarConfig::default();
    assert!(SessionOptions::of(&config).trusted.is_none(), "no key, no list, no read");
    config.auto.shield = Some(ShieldAuto { trusted_wifi: names(&[]) });
    assert_eq!(SessionOptions::of(&config).trusted.as_ref().map(Trusted::as_slice), Some(&[][..]), "an empty list still reads the uplink");
    config.auto.shield = Some(ShieldAuto { trusted_wifi: names(&["Maison-Test"]) });
    assert_eq!(SessionOptions::of(&config).trusted.as_ref().map(Trusted::as_slice), Some(&names(&["Maison-Test"])[..]));
}

#[test]
fn the_list_is_never_formatted() {
    use crate::sources::dbus::{SystemState, Trusted};
    let state = SystemState { trusted: Some(Trusted::new(&names(&["Maison-Test"]))), ..SystemState::default() };
    let shown = format!("{state:?}");
    assert!(!shown.contains("Maison"), "{shown}");
    assert!(shown.contains("Trusted(1 names)"), "{shown}");
}
