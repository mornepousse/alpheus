//! The tests of the bar's messages for the system bus readers (`feed::messages`), on a fake bus.
//!
//! They check the count and order of the messages, the panels when the bus is down, and the
//! uplink riding last.

use super::feed::messages as feed_messages;
use alpheus_bar::state::msg::Msg;
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_sources_dbus::fake::fake_bus::FakeBus;
use alpheus_sources_dbus::nm::wifi::ACCESS_POINT;
use alpheus_sources_dbus::session::system_state::SystemState;
use alpheus_sources_dbus::wire::prop::Prop;
use alpheus_vocab::power::power_state::PowerState;

const AP: &str = "/org/freedesktop/NetworkManager/AccessPoint";

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn messages(s: Option<SystemState>) -> Vec<Msg> {
    feed_messages(s).collect()
}

/// The recorded workstation with its Wi-Fi (active connection 9) on `ssid`.
fn on(ssid: &str) -> FakeBus {
    let mut bus = FakeBus::workstation();
    bus.with_wifi();
    bus.props_mut(&format!("{AP}/10"), ACCESS_POINT).0.insert("Ssid".into(), Prop::Bytes(ssid.as_bytes().to_vec()));
    bus
}

#[test]
fn messages_has_eight_and_the_panels_are_none_when_down() {
    assert_eq!(messages(None).len(), 8);
    assert_eq!(messages(None)[5], Msg::Bt { open: None, state: None });
    assert_eq!(messages(None)[6], Msg::Vpn { open: None, state: None });
    let bt = SystemState { bt: Some(BtView::default()), bt_open: 4, ..SystemState::default() };
    assert_eq!(messages(Some(bt))[5], Msg::Bt { open: Some(4), state: Some(BtView::default()) });
    let vpn = SystemState { vpn: Some(VpnState::default()), vpn_open: 3, ..SystemState::default() };
    assert_eq!(messages(Some(vpn))[6], Msg::Vpn { open: Some(3), state: Some(VpnState::default()) });
}

#[test]
fn messages_for_the_bar() {
    assert_eq!(
        messages(None),
        [
            Msg::Network(None),
            Msg::Bluetooth(None),
            Msg::Battery(None),
            Msg::Profile(None),
            Msg::Wifi { open: None, state: None },
            Msg::Bt { open: None, state: None },
            Msg::Vpn { open: None, state: None },
            Msg::Units(None)
        ],
        "bus down: \"–\" everywhere"
    );
    let s = SystemState {
        network: Some(NetState::Offline),
        bluetooth: None,
        battery: Some(PowerState::default()),
        power: Some(ProfileState::default()),
        ..SystemState::default()
    };
    assert_eq!(
        messages(Some(s)),
        [
            Msg::Network(Some(NetState::Offline)),
            Msg::Bluetooth(None),
            Msg::Battery(Some(PowerState::default())),
            Msg::Profile(Some(ProfileState::default())),
            Msg::Wifi { open: Some(0), state: None },
            Msg::Bt { open: Some(0), state: None },
            Msg::Vpn { open: Some(0), state: None },
            Msg::Units(None)
        ]
    );
}

/// The uplink, from a session of the reader to the bar's messages.
mod session {
    use super::super::feed::messages;
    use super::{AP, names, on};
    use alpheus_bar::state::msg::Msg;
    use alpheus_sources_dbus::fake::fake_bus::FakeBus;
    use alpheus_sources_dbus::fake::step::signal;
    use alpheus_sources_dbus::nm::network::PATH;
    use alpheus_sources_dbus::nm::uplink::Uplink;
    use alpheus_sources_dbus::nm::uplink::trusted::Trusted;
    use alpheus_sources_dbus::nm::wifi::ACCESS_POINT;
    use alpheus_sources_dbus::session::connected::session;
    use alpheus_sources_dbus::session::session_options::SessionOptions;
    use alpheus_sources_dbus::session::system_state::SystemState;
    use alpheus_sources_dbus::session::taps::units_tap::UnitsTap;
    use alpheus_sources_dbus::wire::domain::Domain;
    use alpheus_sources_dbus::wire::domain_log::DomainLog;
    use alpheus_sources_dbus::wire::names::PROPERTIES;
    use alpheus_sources_dbus::wire::prop::Prop;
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
