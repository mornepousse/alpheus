//! Tests of the Wi-Fi follower (`wifi_follow`): the attempt that outlives the panel, its cleanup
//! and its timer. A fake `WifiState` stands for what NetworkManager reports (fictional networks and
//! made-up uuids); no D-Bus and no command: each test passes the times it wants.

use crate::features::quick::app::wifi_follow::WifiFollow;
use crate::features::quick::wifi::Wifi;
use crate::features::quick::wifi::outcome::Outcome;
use crate::features::quick::wifi::pick::Pick;
use crate::features::quick::wifi::{ACTIVATED, ACTIVATION_BOUND, CONNECT_TIMEOUT};
use alpheus_bar::layout::grid::Grid;
use alpheus_config::panels::quick_config::QuickConfig;
use alpheus_quick::layout::line::Line;
use alpheus_quick::panel::quick::WIDTH;
use alpheus_quick::panel::quick_action::QuickAction;
use alpheus_sources::network::portal_ask::PortalAsk;
use alpheus_sources::network::wifi::access_point::AccessPoint;
use alpheus_sources::network::wifi::saved_wifi::SavedWifi;
use alpheus_sources::network::wifi::security::Security;
use alpheus_sources::network::wifi::wifi_device::WifiDevice;
use alpheus_sources::network::wifi::wifi_scope::WifiScope;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_surface::keys::key::Key;
use std::time::Duration;
use std::time::Instant;

const HOME: &str = "11111111-2222-4333-8444-555555555555";
const NEW: &str = "22222222-3333-4444-8555-666666666666";

fn ap(ssid: &str, strength: u8, security: Security) -> AccessPoint {
    AccessPoint { ssid: ssid.as_bytes().to_vec(), strength, security }
}

/// Connected to Maison-Test (80 %, WPA2, saved); Labo-Test (70 %, 802.1X), Bureau-Test (60 %,
/// WPA2) and Cafe-Libre (40 %, open) around (fictional networks).
fn state() -> WifiState {
    let home = ap("Maison-Test", 80, Security::Psk);
    WifiState {
        enabled: true,
        device: Some(WifiDevice {
            state: ACTIVATED,
            active: Some(home.clone()),
            active_uuid: Some(HOME.into()),
            access_points: Some(vec![
                ap("Cafe-Libre", 40, Security::Open),
                home,
                ap("Bureau-Test", 60, Security::Psk),
                ap("Labo-Test", 70, Security::Enterprise),
            ]),
            saved: Some(vec![SavedWifi { uuid: HOME.into(), ssid: b"Maison-Test".to_vec() }]),
        }),
        stale: false,
    }
}

fn device(s: &mut WifiState) -> &mut WifiDevice {
    s.device.as_mut().expect("a device")
}

fn config() -> QuickConfig {
    QuickConfig {
        wifi_more: alpheus_common::exec::argv::Override::Run(alpheus_common::exec::argv::Argv::fixed(&["fake-more"])),
        ..QuickConfig::default()
    }
}

/// The detail open on `s`, fitted (the first network chosen).
fn open(s: WifiState) -> Wifi {
    let mut w = Wifi { state: Some(s), ..Wifi::default() };
    w.open_detail();
    w.fit(&config(), PortalAsk::default());
    w
}

fn run(parts: &[&str], what: &str) -> QuickAction {
    QuickAction::Run { argv: parts.iter().map(|s| s.to_string()).collect(), what: what.into() }
}

fn pick(w: &mut Wifi, label: &str) {
    w.pick = Pick::Network(label.as_bytes().to_vec());
}

fn typed(w: &mut Wifi, text: &str, t: Instant) {
    for c in text.chars() {
        w.key(&config(), Key::Char(c), t);
    }
}

/// `w`'s state with the device at `state`, on `active` (an access point of that SSID) or none.
fn device_at(w: &mut Wifi, state: u32, active: Option<&str>, t: Instant) -> (QuickAction, Option<&'static str>) {
    let mut s = w.state.clone().expect("a state");
    let d = device(&mut s);
    d.state = state;
    d.active = active.map(|a| ap(a, 60, Security::Psk));
    w.set_state(Some(s), t)
}

fn saved_added(w: &mut Wifi, uuid: &str, ssid: &str, t: Instant) {
    let mut s = w.state.clone().expect("a state");
    device(&mut s).saved.as_mut().expect("saved").push(SavedWifi { uuid: uuid.into(), ssid: ssid.as_bytes().to_vec() });
    w.set_state(Some(s), t);
}

/// The text of `label`'s row as drawn.
fn row_of(w: &Wifi, label: &str) -> Grid {
    let nets = w.networks();
    let i = nets.iter().position(|n| n.label == label).expect("listed");
    let mut g = Grid::empty(WIDTH + 2);
    w.draw(&mut g, Line::Network(i), &nets, false);
    g
}

fn delete(uuid: &str) -> QuickAction {
    run(&["nmcli", "connection", "delete", "uuid", uuid], "wifi delete the failed profile")
}

/// The panel closing on `w` with its attempt under way: the follower it leaves. See docs/decisions.md,
/// "A Wi-Fi attempt on a new network outlives the quick panel".
fn closed_during(w: &mut Wifi) -> Option<WifiFollow> {
    WifiFollow::leaving(w)
}

/// `base` with its device at `state` on `active`, and `saved` added.
fn followed(base: &WifiState, state: u32, active: Option<&str>, saved: &[(&str, &str)]) -> WifiState {
    let mut s = base.clone();
    let d = device(&mut s);
    d.state = state;
    d.active = active.map(|a| ap(a, 60, Security::Psk));
    for (uuid, ssid) in saved {
        d.saved.get_or_insert_with(Vec::new).push(SavedWifi { uuid: (*uuid).into(), ssid: ssid.as_bytes().to_vec() });
    }
    s
}

/// Closing the panel during an attempt on a new network leaves a follower that still deletes the
/// profile a failure leaves behind, by NetworkManager's word or the timeout.
#[test]
fn closing_during_a_failing_new_network_attempt_still_deletes_its_profile() {
    let (c, t) = (config(), Instant::now());
    let mut w = open(state());
    pick(&mut w, "Bureau-Test");
    w.key(&c, Key::Enter, t);
    typed(&mut w, "fake-pass", t);
    w.key(&c, Key::Enter, t);
    w.password_sent();
    let mut f = closed_during(&mut w).expect("a new network: followed");
    assert!(w.attempt.is_none(), "moved out of the panel");
    assert_eq!((f.scope(), f.deadline()), (WifiScope::Detail, t + CONNECT_TIMEOUT));
    let base = state();
    assert_eq!(f.set_state(Some(followed(&base, 60, Some("Bureau-Test"), &[(NEW, "Bureau-Test")]))), Outcome::Waiting);
    assert_eq!(
        f.set_state(Some(followed(&base, 30, None, &[(NEW, "Bureau-Test")]))),
        Outcome::Failed { why: "the activation failed", cleanup: Some(delete(NEW)) }
    );
    let mut w = open(state());
    pick(&mut w, "Cafe-Libre");
    w.key(&c, Key::Enter, t);
    let mut f = closed_during(&mut w).expect("an open network: followed");
    assert_eq!(f.set_state(Some(followed(&base, ACTIVATED, Some("Maison-Test"), &[(NEW, "Cafe-Libre")]))), Outcome::Waiting);
    assert_eq!(f.due((t + CONNECT_TIMEOUT).checked_sub(Duration::from_millis(1)).unwrap()), Outcome::Waiting);
    assert_eq!(f.due(t + CONNECT_TIMEOUT), Outcome::Failed { why: "no answer in 20 s", cleanup: Some(delete(NEW)) });
}

/// A follower whose attempt succeeds deletes nothing; a saved network's attempt is dropped with the
/// panel; a panel opened again takes the attempt back.
#[test]
fn a_follower_deletes_nothing_on_success_and_a_saved_network_is_not_followed() {
    let (c, t) = (config(), Instant::now());
    let base = state();
    let mut w = open(state());
    pick(&mut w, "Cafe-Libre");
    w.key(&c, Key::Enter, t);
    let mut f = closed_during(&mut w).expect("followed");
    assert_eq!(f.set_state(Some(followed(&base, 50, Some("Cafe-Libre"), &[(NEW, "Cafe-Libre")]))), Outcome::Waiting);
    assert_eq!(f.set_state(Some(followed(&base, ACTIVATED, Some("Cafe-Libre"), &[(NEW, "Cafe-Libre")]))), Outcome::Connected);
    assert_eq!(f.set_state(None), Outcome::Gone, "NetworkManager gone: nothing left to clean");
    let mut s = state();
    let d = device(&mut s);
    (d.state, d.active, d.active_uuid) = (30, None, None);
    let mut w = open(s);
    pick(&mut w, "Maison-Test");
    assert!(matches!(w.key(&c, Key::Enter, t), QuickAction::Run { .. }), "connection up uuid");
    assert!(closed_during(&mut w).is_none(), "a saved network leaves no profile behind: not followed");
    let mut w = open(state());
    pick(&mut w, "Cafe-Libre");
    w.key(&c, Key::Enter, t);
    let f = closed_during(&mut w).expect("followed");
    let mut again = open(state());
    f.resume(&mut again);
    assert!(again.attempt.as_ref().is_some_and(|a| a.ssid == b"Cafe-Libre"), "the reopened panel inherits it");
    assert_eq!(again.scope(), WifiScope::Detail);
    pick(&mut again, "Bureau-Test");
    assert_eq!(again.key(&c, Key::Enter, t), QuickAction::Nothing, "no second attempt");
}

/// The state the D-Bus thread resends through another domain's outage (BlueZ, UPower, the power
/// profile) was read before it, and nothing new comes for the backoff: an attempt that
/// expires on it never deletes (NetworkManager may have connected meanwhile); a state read
/// after the outage, still disconnected, deletes. The display stays as it was.
#[test]
fn an_attempt_expiring_on_a_state_from_before_an_outage_keeps_its_profile() {
    let (c, t) = (config(), Instant::now());
    let base = state();
    // Between the old network's deactivation and ours preparing, the new profile listed.
    let between = followed(&base, 30, None, &[(NEW, "Bureau-Test")]);
    let stale = WifiState { stale: true, ..between.clone() };
    let attempt = || {
        let mut w = open(state());
        pick(&mut w, "Bureau-Test");
        w.key(&c, Key::Enter, t);
        typed(&mut w, "fake-pass", t);
        w.key(&c, Key::Enter, t);
        w.password_sent();
        w
    };
    // The follower.
    let mut f = closed_during(&mut attempt()).expect("followed");
    assert_eq!(f.set_state(Some(between.clone())), Outcome::Waiting);
    assert_eq!(f.set_state(Some(stale.clone())), Outcome::Waiting);
    assert_eq!(f.due(t + CONNECT_TIMEOUT), Outcome::Failed { why: "no fresh state since an outage", cleanup: None });
    let mut f = closed_during(&mut attempt()).expect("followed");
    assert_eq!(f.set_state(Some(stale.clone())), Outcome::Waiting);
    assert_eq!(f.set_state(Some(between.clone())), Outcome::Waiting, "read after the outage");
    assert_eq!(f.due(t + CONNECT_TIMEOUT), Outcome::Failed { why: "no answer in 20 s", cleanup: Some(delete(NEW)) });
    // The panel: `failed` shown all the same, the profile kept.
    let mut w = attempt();
    w.set_state(Some(between.clone()), t);
    let shown = (w.value(), w.networks());
    w.set_state(Some(stale.clone()), t);
    assert_eq!((w.value(), w.networks()), shown, "the display unchanged");
    let (run, failed, redraw) = w.due(t + CONNECT_TIMEOUT);
    assert_eq!((run, failed, redraw), (vec![], Some("no fresh state since an outage"), true));
    assert!(w.failed.as_ref().is_some_and(|(ssid, _)| ssid == b"Bureau-Test"), "shown failed");
    let mut w = attempt();
    w.set_state(Some(stale), t);
    w.set_state(Some(between), t);
    assert_eq!(w.due(t + CONNECT_TIMEOUT), (vec![delete(NEW)], Some("no answer in 20 s"), true));
}

/// A slow activation never loses its profile. Still activating
/// on its network at 20 s: the deadline moves to 60 s from the start; still activating then: it
/// ends, nothing deleted; activated meanwhile: connected. The follower keeps the same deadline.
#[test]
fn a_slow_activation_keeps_its_profile() {
    let (c, t) = (config(), Instant::now());
    let slow = |active: Option<&str>| {
        let mut w = open(state());
        pick(&mut w, "Cafe-Libre");
        w.key(&c, Key::Enter, t);
        saved_added(&mut w, NEW, "Cafe-Libre", t);
        device_at(&mut w, 70, active, t);
        w
    };
    let mut w = slow(Some("Cafe-Libre"));
    assert_eq!(w.due(t + CONNECT_TIMEOUT), (vec![], None, false), "20 s, still activating: no delete");
    assert_eq!(w.deadline(), Some(t + ACTIVATION_BOUND));
    assert!(row_of(&w, "Cafe-Libre").text().trim_end().ends_with(" …"));
    assert_eq!(w.due(t + ACTIVATION_BOUND), (vec![], Some("still activating after 60 s"), true), "60 s: ends, its profile kept");
    assert!(w.attempt.is_none());
    let mut w = slow(None);
    assert_eq!(w.due(t + CONNECT_TIMEOUT), (vec![], None, false), "its access point unread: waits too");
    let mut w = slow(Some("Cafe-Libre"));
    w.due(t + CONNECT_TIMEOUT);
    assert_eq!(device_at(&mut w, ACTIVATED, Some("Cafe-Libre"), t + Duration::from_secs(30)), (QuickAction::Redraw, None));
    assert!(w.attempt.is_none() && w.failed.is_none(), "connected at 30 s, nothing deleted");
    let mut w = slow(Some("Bureau-Test"));
    assert_eq!(w.due(t + CONNECT_TIMEOUT).0, vec![delete(NEW)], "activating another network: a failure, cleaned");
    let mut w = slow(Some("Cafe-Libre"));
    let mut f = WifiFollow::leaving(&mut w).expect("followed");
    assert_eq!(f.due(t + CONNECT_TIMEOUT), Outcome::Waiting);
    assert_eq!(f.deadline(), t + ACTIVATION_BOUND, "the follower's timer moves too");
    assert_eq!(f.due(t + ACTIVATION_BOUND), Outcome::Failed { why: "still activating after 60 s", cleanup: None });
}
