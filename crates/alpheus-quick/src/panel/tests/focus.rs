//! Tests of the sections the panel opens on (`Focus`): each detail asked for is open at once, the
//! state arriving never moves it, and a section without its row falls back to the first row.

use super::quick::*;
use super::vpn_panel::vpn_state;
use crate::layout::draw::rows;
use crate::layout::row::Row;
use crate::panel::focus::{Focus, focus_of};
use crate::panel::quick::*;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::input::actions::{action, module_popup_of};
use alpheus_bar::input::button::Button;
use alpheus_bar::layout::target::Target;
use alpheus_bar::state::bar::Bar;
use alpheus_bar::state::msg::Msg;
use alpheus_common::backends::sound::volume::Volume;
use alpheus_compositor::state::example::example;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::network::wifi::wifi_scope::WifiScope;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_sources::resources::sample::Sample;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_surface::keys::key::Key;
use alpheus_vocab::popup::module_popup::ModulePopup;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::charge_limit::ChargeLimit;
use alpheus_vocab::power::power_state::PowerState;
use alpheus_vocab::shield::shield_view::ShieldView;
use std::time::Instant;

fn texts(w: &World, q: &Quick) -> Vec<String> {
    row_texts(&rows(&w.live(), q))
}

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn no_device() -> Option<WifiState> {
    Some(WifiState { enabled: true, device: None, stale: false })
}

#[test]
fn wifi_focus_opens_the_detail_before_the_state() {
    let w = World::full();
    let q = panel_opened_on(&w, Focus::Wifi);
    assert!(q.wifi.open && q.selected == Row::Wifi, "the detail, at once");
    assert!(!q.detail, "no sink detail under it");
    let t = texts(&w, &q);
    assert!(t[0].trim_start().starts_with("‹ Wi-Fi"), "{t:?}");
    assert!(t.iter().any(|l| l.trim() == "…"), "the list reads …: {t:?}");
    assert_eq!(q.wifi_scope(), WifiScope::Detail, "and asks the D-Bus thread for the detail's lists");
}

#[test]
fn the_state_arriving_never_moves_the_selection() {
    let (w, t) = (World::full(), Instant::now());
    let l = w.live();
    let mut q = panel_opened_on(&w, Focus::Wifi);
    q.key(&l, Key::Down, false, t);
    let news = q.follow_wifi(&l, Some(wifi_state(true, true, false)), t);
    assert_eq!(news.into_action(), run_of(&["nmcli", "device", "wifi", "rescan"], "wifi rescan"), "the first state rescans, once");
    assert!(q.wifi.open && q.selected == Row::Wifi && !q.detail, "the user's key: nothing moved, nothing closed");
    assert!(!q.wifi.awaiting);
    assert!(!texts(&w, &q).iter().any(|l| l.trim() == "…"), "the list is the state's now");
    let again = q.follow_wifi(&l, Some(wifi_state(true, true, false)), t);
    assert_eq!(again.into_action(), QuickAction::Redraw, "once only");
    assert!(q.wifi.open && q.selected == Row::Wifi);
}

#[test]
fn vpn_focus_opens_the_detail_at_once() {
    let (w, t) = (World::full(), Instant::now());
    let l = w.live();
    let mut q = panel_opened_on(&w, Focus::Vpn);
    assert!(q.vpn.open && q.selected == Row::Vpn);
    assert!(texts(&w, &q)[0].contains("‹ VPN") && texts(&w, &q)[0].ends_with('…'), "{:?}", texts(&w, &q)[0]);
    q.key(&l, Key::Down, false, t);
    q.follow_vpn(&l, Some(vpn_state(2, &[])), t);
    assert!(q.vpn.open && q.selected == Row::Vpn, "the state arrived: nothing moved");
    assert!(!texts(&w, &q)[0].ends_with('…'), "the … goes with the wait");
}

fn shield_world() -> World {
    let mut w = World::full();
    w.shield = Some(ShieldView { state: Some(false), switching: false, failed_until: None, can_list: true, can_allow: true });
    w
}

#[test]
fn shield_focus_opens_the_shield_detail() {
    let w = shield_world();
    let q = panel_opened_on(&w, Focus::Shield);
    assert!(q.shield.open && q.selected == Row::Shield);
    assert!(texts(&w, &q)[0].trim_start().starts_with("‹ Shield"), "{:?}", texts(&w, &q));
}

#[test]
fn dnd_focus_opens_the_dnd_detail() {
    let w = World::full();
    let q = panel_opened_on(&w, Focus::Dnd);
    assert!(q.dnd.open && q.selected == Row::Dnd);
    let t = texts(&w, &q);
    assert!(t[0].trim_start().starts_with("‹ Do not disturb"), "{t:?}");
    for label in ["Off", "30 minutes", "1 hour", "2 hours", "Until 08:00", "Until I turn it off"] {
        assert!(t.iter().any(|l| l.ends_with(label)), "{label}: {t:?}");
    }
}

fn battery_world() -> World {
    let mut w = World::full();
    let limit = ChargeLimit { limited: true, start: Some(75), end: Some(80), health: Some(87), cycles: Some(277), one_shot: false };
    w.battery = Some(PowerState {
        laptop: Some(Battery { percent: 64, charge: Charge::PendingCharge }),
        peripherals: vec![],
        limit: Some(limit),
        on_mains: Some(true),
    });
    w
}

#[test]
fn battery_focus_selects_the_battery_row_without_detail() {
    let w = battery_world();
    let q = panel_opened_on(&w, Focus::Battery);
    assert_eq!(q.selected, Row::Battery);
    assert!(!q.battery.open, "the row, no detail");
    assert_eq!(focus_of(&Target::Module(ModuleId::Battery)), Focus::Battery);
}

#[test]
fn a_focus_without_its_row_falls_back_to_the_first() {
    let t = Instant::now();
    let w = World::full();
    let l = w.live();
    for focus in [Focus::Battery, Focus::Shield] {
        let q = panel_opened_on(&w, focus);
        assert_eq!((q.selected, q.shield.open, q.battery.open), (Row::Volume, false, false), "{focus:?}");
    }
    let off = World { dnd: None, ..World::full() };
    let q = panel_opened_on(&off, Focus::Dnd);
    assert!(!q.dnd.open && q.selected == Row::Volume, "no notifications module");
    // The Wi-Fi and the VPN are known only once their state arrives: a state without a device or a
    // profile lets the detail go and selects the first row.
    let mut wifi = panel_opened_on(&w, Focus::Wifi);
    wifi.follow_wifi(&l, no_device(), t);
    assert!(!wifi.wifi.open && wifi.selected == Row::Volume, "no Wi-Fi device");
    let mut vpn = panel_opened_on(&w, Focus::Vpn);
    vpn.follow_vpn(&l, Some(VpnState { profiles: vec![], active: vec![] }), t);
    assert!(!vpn.vpn.open && vpn.selected == Row::Volume, "no VPN profile");
    let mut gone = panel_opened_on(&w, Focus::Wifi);
    gone.follow_wifi(&l, None, t);
    assert!(!gone.wifi.open && gone.selected == Row::Volume, "NetworkManager gone");
}

#[test]
fn a_detail_left_before_the_state_stays_left() {
    let (w, t) = (World::full(), Instant::now());
    let l = w.live();
    let mut q = panel_opened_on(&w, Focus::Wifi);
    q.key(&l, Key::Escape, false, t);
    assert!(!q.wifi.open && !q.wifi.awaiting, "Esc: back on the rows, the wait over");
    q.follow_wifi(&l, Some(wifi_state(true, true, false)), t);
    assert!(!q.wifi.open, "the state arriving opens nothing");
}

/// A bar with every module fed, as the clicks' tests have it (`actions/tests.rs`).
fn full() -> Bar {
    let mut b = Bar::new(BarConfig::default());
    b.apply(Msg::Compositor(Some(example())));
    b.apply(Msg::Sound(Some(SoundState { sink: Some(Volume { percent: 84, muted: false }), ..SoundState::default() })));
    b.apply(Msg::Network(Some(NetState::Offline)));
    b.apply(Msg::Bluetooth(Some(BtState::On { devices: vec![] })));
    b.apply(Msg::Battery(Some(PowerState {
        laptop: Some(Battery { percent: 93, charge: Charge::Charging }),
        peripherals: vec![],
        ..Default::default()
    })));
    b.apply(Msg::Resources(Sample { cpu: Some(12), memory: Some(61), temperature: Some(60), ..Sample::default() }));
    b
}

#[test]
fn quick_cell_left_opens_the_whole_panel() {
    use crate::panel::focus::Focus;
    let t = Target::Module(ModuleId::Quick);
    assert_eq!(focus_of(&t), Focus::Top);
    assert_eq!(module_popup_of(&t, Button::Left, true), Some(ModulePopup::Quick));
    assert_eq!(action(&full(), "eDP-1", &t, Button::Left), None, "the popup's, no command");
}

#[test]
fn battery_left_click_with_quick_opens_the_panel_on_battery() {
    use crate::panel::focus::Focus;
    let t = Target::Module(ModuleId::Battery);
    assert_eq!(module_popup_of(&t, Button::Left, true), Some(ModulePopup::Quick));
    assert_eq!(focus_of(&t), Focus::Battery);
    assert_eq!(action(&full(), "eDP-1", &t, Button::Left), None);
}
