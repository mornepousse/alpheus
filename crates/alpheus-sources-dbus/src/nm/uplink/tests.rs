use super::*;
use crate::fake::fake_bus::FakeBus;
use crate::nm::network::ACTIVE;
use crate::nm::network::PATH;
use crate::nm::wifi::ACCESS_POINT;
use crate::wire::prop::Prop;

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

#[test]
fn the_options_carry_the_list_only_with_the_key() {
    use alpheus_config::bar::bar_config::BarConfig;

    use crate::session::session_options::SessionOptions;

    use crate::nm::uplink::trusted::Trusted;
    use alpheus_config::commands::shield_auto::ShieldAuto;
    let mut config = BarConfig::default();
    assert!(SessionOptions::of(&config).trusted.is_none(), "no key, no list, no read");
    config.auto.shield = Some(ShieldAuto { trusted_wifi: names(&[]) });
    assert_eq!(SessionOptions::of(&config).trusted.as_ref().map(Trusted::as_slice), Some(&[][..]), "an empty list still reads the uplink");
    config.auto.shield = Some(ShieldAuto { trusted_wifi: names(&["Maison-Test"]) });
    assert_eq!(SessionOptions::of(&config).trusted.as_ref().map(Trusted::as_slice), Some(&names(&["Maison-Test"])[..]));
}

#[test]
fn the_list_is_never_formatted() {
    use crate::nm::uplink::trusted::Trusted;
    use crate::session::system_state::SystemState;
    let state = SystemState { trusted: Some(Trusted::new(&names(&["Maison-Test"]))), ..SystemState::default() };
    let shown = format!("{state:?}");
    assert!(!shown.contains("Maison"), "{shown}");
    assert!(shown.contains("Trusted(1 names)"), "{shown}");
}
