//! The Network tab's whole screen at 80 by 24, as a snapshot.

use crate::app::center::testing::ready_app;
use crate::state::loadable::Loadable;
use crate::state::tab::Tab;
use crate::ui::testing::draw;
use alpheus_common::wire::shield::blocked_device::BlockedDevice;
use alpheus_common::wire::shield::{NOT_CONFIGURED, ShieldBody};
use std::time::Instant;

#[test]
fn the_network_tab_at_80_by_24_matches_its_snapshot() {
    let mut a = ready_app();
    a.go_tab(Tab::Network, Instant::now());
    insta::assert_snapshot!("network_tab", draw(&a, 80, 24).0.join("\n"));
}

/// The Network tab with the daemon's Shield answer `body`, drawn at `w` by `h`.
fn shield_tab(body: Loadable<ShieldBody>, w: u16, h: u16) -> String {
    let mut a = ready_app();
    a.data.shield = body;
    a.go_tab(Tab::Network, Instant::now());
    draw(&a, w, h).0.join("\n")
}

fn two_devices() -> Loadable<ShieldBody> {
    let d = |id, vid_pid: &str, name: &str| BlockedDevice { id, vid_pid: vid_pid.into(), name: name.into() };
    Loadable::Ready(ShieldBody::Listed(vec![d(3, "1234:5678", "Example Stick"), d(5, "abcd:0001", "Example Keyboard")]))
}

#[test]
fn shield_on_with_two_devices_at_80_by_24_and_87_by_26() {
    insta::assert_snapshot!("shield_on_80x24", shield_tab(two_devices(), 80, 24));
    insta::assert_snapshot!("shield_on_87x26", shield_tab(two_devices(), 87, 26));
}

#[test]
fn shield_off_at_80_by_24_and_87_by_26() {
    insta::assert_snapshot!("shield_off_80x24", shield_tab(Loadable::Ready(ShieldBody::Off), 80, 24));
    insta::assert_snapshot!("shield_off_87x26", shield_tab(Loadable::Ready(ShieldBody::Off), 87, 26));
}

#[test]
fn a_shield_that_is_not_configured_draws_no_block() {
    let text = shield_tab(Loadable::Failed(NOT_CONFIGURED.into()), 87, 26);
    assert!(!text.contains("Shield"), "{text}");
    // The same screen as the tab without any Shield answer at all being hidden: the earlier
    // snapshot is this one at 80 by 24.
    insta::assert_snapshot!("shield_hidden_87x26", text);
}

#[test]
fn the_words_of_the_states_without_devices() {
    for (body, word) in [
        (Loadable::Loading, "Reading…"),
        (Loadable::Ready(ShieldBody::Listed(vec![])), "No blocked device"),
        (Loadable::Ready(ShieldBody::Unlisted), "Cannot list the devices"),
        (Loadable::Ready(ShieldBody::Off), "Shield is off"),
        (Loadable::Failed("the alpheus daemon is not running".into()), "the alpheus daemon is not running"),
    ] {
        let text = shield_tab(body, 87, 30);
        assert!(text.contains(word), "{word}: {text}");
    }
}

fn with_airplane(state: alpheus_common::radios::rfkill::airplane::Airplane) -> crate::app::center::App {
    let mut a = ready_app();
    a.go_tab(Tab::Network, Instant::now());
    a.data.airplane = Loadable::Ready(Some(state));
    a
}

#[test]
fn the_airplane_row_comes_first() {
    use alpheus_common::radios::rfkill::airplane::Airplane;
    insta::assert_snapshot!("network_tab_airplane_off", draw(&with_airplane(Airplane::Off), 80, 24).0.join("\n"));
    insta::assert_snapshot!("network_tab_airplane_on", draw(&with_airplane(Airplane::On), 80, 24).0.join("\n"));
    let hard = draw(&with_airplane(Airplane::HardBlocked), 80, 24).0.join("\n");
    assert!(hard.contains("Airplane mode") && hard.contains("hard blocked"), "{hard}");
}

#[test]
fn the_vpn_section_lists_the_profiles() {
    use alpheus_common::backends::network::vpn_profile::VpnProfile;
    let mut a = ready_app();
    a.go_tab(Tab::Network, Instant::now());
    a.data.vpn = Loadable::Ready(vec![
        VpnProfile { name: "work-vpn".into(), uuid: "11111111-2222-4333-8444-555555555555".into(), active: true },
        VpnProfile { name: "home-wg".into(), uuid: "11111111-2222-4333-8444-666666666666".into(), active: false },
    ]);
    insta::assert_snapshot!("network_tab_vpn", draw(&a, 80, 24).0.join("\n"));
}

#[test]
fn the_wifi_list_shows_signal_lock_and_tag() {
    use alpheus_common::backends::network::wifi::WifiNetwork;
    use alpheus_common::backends::network::wifi::security::WifiSecurity;
    let net = |ssid: &str, signal, security, saved: bool, active| WifiNetwork {
        ssid: ssid.as_bytes().to_vec(),
        signal,
        security,
        saved: saved.then(|| "11111111-2222-4333-8444-000000000002".to_string()),
        active,
    };
    let mut a = ready_app();
    a.go_tab(Tab::Network, Instant::now());
    a.data.wifi = Loadable::Ready(vec![
        net("home-5g", 80, WifiSecurity::Psk, true, true),
        net("cafe-guest", 45, WifiSecurity::Open, false, false),
        net("\u{1b}[31mevil", 20, WifiSecurity::Psk, false, false),
    ]);
    let text = draw(&a, 80, 24).0.join("\n");
    assert!(!text.contains('\u{1b}'), "an SSID is cleaned before it is drawn");
    insta::assert_snapshot!("network_tab_wifi_list", text);
}

#[test]
fn share_and_log_in_are_rows_above_more() {
    use alpheus_common::backends::network::wifi::WifiNetwork;
    use alpheus_common::backends::network::wifi::security::WifiSecurity;
    let mut a = ready_app();
    a.go_tab(Tab::Network, Instant::now());
    a.wifi_share = Some("/opt/alpheus/alpheus-wifi-qr".into());
    a.data.portal = Loadable::Ready(true);
    a.data.wifi = Loadable::Ready(vec![WifiNetwork {
        ssid: b"home-5g".to_vec(),
        signal: 80,
        security: WifiSecurity::Psk,
        saved: Some("11111111-2222-4333-8444-000000000002".into()),
        active: true,
    }]);
    let text = draw(&a, 80, 24).0.join("\n");
    let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("{s} in\n{text}"));
    assert!(at("home-5g") < at("[ Share network ]") && at("[ Share network ]") < at("[ Log in… ]") && at("[ Log in… ]") < at("[ More… ]"));
}
