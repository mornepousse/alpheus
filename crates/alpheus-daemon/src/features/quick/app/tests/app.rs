//! Tests of the quick panel's wiring (`app.rs`): the Wi-Fi follower, the open panel's state, the
//! Bluetooth and VPN views, the password's hand-over.

use crate::features::quick::app::out::Out;
use crate::features::quick::app::wifi_follow::{WifiFollow, followed, resumed, wifi_closed, wifi_scope};
use crate::features::quick::app::{QuickApp, dnd_read};
use crate::features::quick::spawn;
use crate::features::quick::spawn::quick_spawn_secret;
use crate::features::quick::wifi::outcome::Outcome;
use crate::features::quick::{self};
use crate::shell::debounce::verb_debounced;
use crate::shell::popup::popups::Popups;
use alpheus_bar::state::bar::Bar;
use alpheus_bar::state::msg::Msg;
use alpheus_common::backends::sound::volume::Volume;
use alpheus_common::dnd::choices::dnd_request;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_config::{bar::bar_config::BarConfig, panels::quick_config::QuickConfig};
use alpheus_quick::details::wifi::Wifi;
use alpheus_quick::details::wifi::attempt::Attempt;
use alpheus_quick::details::wifi::pick::Pick;
use alpheus_quick::layout::row::{Row, shown};
use alpheus_quick::panel::focus::Focus;
use alpheus_quick::panel::live::Live;
use alpheus_quick::panel::quick::Quick;
use alpheus_quick::panel::quick_action::QuickAction;
use alpheus_quick::panel::taken::bt_scope_for;
use alpheus_quick::panel::taken::{
    bluez_left, opened_sound, panel_bt, panel_vpn, panel_wifi, taken_bt, taken_headset, taken_sinks, taken_vpn, taken_wifi,
};
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_sources::network::vpn::vpn_scope::VpnScope;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::network::wifi::wifi_scope::WifiScope;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_sources::sound::headset::Headset;
use alpheus_sources::sound::sink::Sink;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_sources_dbus::nm::wifi::wifi_tap::WifiTap;
use alpheus_surface::keys::key::Key;
use std::sync::Arc;
use std::time::Instant;

/// `spawn::spawn_logged` of a line's words, as the panel's actions give them.
fn spawn_logged(exec: &dyn alpheus_common::exec::executor::Executor, q: Option<&mut Quick>, argv: &[String], what: &str) -> Option<String> {
    spawn::spawn_logged(exec, q, &alpheus_common::exec::argv::Argv::new(argv.to_vec()).unwrap(), what)
}

/// `spawn::spawn_logged_scoped` of a line's words.
fn spawn_logged_scoped(
    exec: &dyn alpheus_common::exec::executor::Executor,
    runtime_dir: &std::path::Path,
    path_dirs: &[std::path::PathBuf],
    q: Option<&mut Quick>,
    argv: &[String],
    what: &str,
) -> Option<String> {
    let command = alpheus_common::exec::argv::Argv::new(argv.to_vec()).unwrap();
    spawn::spawn_logged_scoped(exec, runtime_dir, path_dirs, q, &command, what)
}

/// Closing the panel lets the D-Bus thread go back to reading nothing, unless
/// an attempt on a new network is still followed: then the detail's reading stays, so a failed
/// new profile is still seen (and deleted) after the panel went.
#[test]
fn closing_the_panel_keeps_the_detail_read_while_an_attempt_is_followed() {
    let follow = WifiFollow::new(Attempt::new(b"Cafe-Libre", true, None, Instant::now()));
    let tap = WifiTap::new().unwrap();
    tap.set(WifiScope::Detail);
    wifi_closed(&tap, Some(&follow));
    assert_eq!(tap.scope(), WifiScope::Detail, "a follower: still read");
    wifi_closed(&tap, None);
    assert_eq!(tap.scope(), WifiScope::Closed, "nothing followed: nothing read");
    assert_eq!(wifi_scope(WifiScope::Row, Some(&follow)), WifiScope::Detail, "the wider of the two");
    assert_eq!(wifi_scope(WifiScope::Detail, None), WifiScope::Detail);
    assert_eq!(wifi_scope(WifiScope::Row, None), WifiScope::Row);
}

/// A Wi-Fi message's state goes to the open panel; the message left for the
/// bar carries nothing.
#[test]
fn a_wifi_message_goes_to_the_panel_and_leaves_nothing_for_the_bar() {
    let state = WifiState { enabled: true, device: None, stale: false };
    let mut m = Msg::Wifi { open: Some(2), state: Some(state.clone()) };
    assert_eq!(taken_wifi(&mut m), Some((Some(2), Some(state))));
    assert_eq!(m, Msg::Wifi { open: Some(2), state: None }, "emptied");
    assert_eq!(
        taken_wifi(&mut Msg::Wifi { open: Some(2), state: None }),
        Some((Some(2), None)),
        "NetworkManager gone: the panel hears it too"
    );
    assert_eq!(taken_wifi(&mut Msg::Profile(None)), None, "only a Wi-Fi message");
}

/// A follower waits while the attempt does; once it ends it is dropped (the tap
/// then goes Closed, the timer disarms), a failure logged once and its new profile deleted
/// through the executor; a success or NetworkManager gone deletes nothing.
#[test]
fn a_follower_ends_with_its_attempt_and_deletes_only_a_failed_new_profile() {
    let delete = "nmcli connection delete uuid 22222222-3333-4444-8555-666666666666".to_string();
    let cleanup = || {
        Some(QuickAction::Run { argv: quick::argv(&delete.split(' ').collect::<Vec<_>>()), what: "wifi delete the failed profile".into() })
    };
    let follower = || Some(WifiFollow::new(Attempt::new(b"Cafe-Libre", true, None, Instant::now())));
    let fake = FakeExecutor::new();
    fake.ok(&delete, "");
    let mut f = follower();
    assert!(followed(&fake, &mut f, Outcome::Waiting).is_empty());
    assert!(f.is_some(), "waiting: still followed");
    let lines = followed(&fake, &mut f, Outcome::Failed { why: "the activation failed", cleanup: cleanup() });
    assert_eq!(lines, ["quick: wifi connection failed (the activation failed)", "quick: wifi delete the failed profile"]);
    assert!(f.is_none(), "ended: dropped");
    assert_eq!(fake.calls(), std::slice::from_ref(&delete), "the delete through the executor");
    let fake = FakeExecutor::new();
    let mut f = follower();
    assert!(followed(&fake, &mut f, Outcome::Connected).is_empty());
    assert!(f.is_none() && fake.calls().is_empty(), "connected: dropped, nothing deleted");
    let mut f = follower();
    assert_eq!(followed(&fake, &mut f, Outcome::Gone), ["quick: wifi connection failed (NetworkManager went away)"]);
    assert!(f.is_none() && fake.calls().is_empty());
    let mut f = follower();
    assert_eq!(
        followed(&fake, &mut f, Outcome::Failed { why: "no answer in 20 s", cleanup: None }),
        ["quick: wifi connection failed (no answer in 20 s)"]
    );
    assert!(f.is_none() && fake.calls().is_empty(), "no profile made: nothing deleted");
}

/// A panel reopened on the Wi-Fi (the network module, `--quick wifi`) while an
/// attempt is followed takes it back and opens the detail at once from the state it carried
/// (no word of the D-Bus thread is coming: its scope never changed), with its one rescan.
#[test]
fn a_panel_reopened_on_the_wifi_takes_the_attempt_back_and_opens_the_detail() {
    let t = Instant::now();
    let bar = Bar::new(BarConfig::default());
    let live = quick::live(&bar, quick::DndRead::default());
    let mut first = panel_with_the_wifi_detail_on("Cafe-Libre");
    let QuickAction::Run { .. } = first.wifi.key(&QuickConfig::default(), Key::Enter, t) else { panic!("an open network") };
    let follow = WifiFollow::leaving(&mut first.wifi).expect("a new network: followed");
    let mut q = Quick::new(Focus::Wifi, &live, vec![], None, [None, None], 20);
    let action = resumed(&mut q, follow);
    assert_eq!(action, quick::run(&["nmcli", "device", "wifi", "rescan"], "wifi rescan"), "the detail opened");
    assert!(q.wifi.open && q.selected == Row::Wifi && q.wifi.attempt.is_some(), "taken back, the detail open");
    assert!(!q.wifi.awaiting, "spent");
    let mut top = Quick::new(Focus::Top, &live, vec![], None, [None, None], 20);
    let mut again = panel_with_the_wifi_detail_on("Cafe-Libre");
    again.wifi.key(&QuickConfig::default(), Key::Enter, t);
    let follow = WifiFollow::leaving(&mut again.wifi).expect("followed");
    assert_eq!(resumed(&mut top, follow), QuickAction::Redraw, "opened on the top: no detail");
    assert!(!top.wifi.open && top.wifi.attempt.is_some());
}

/// Both orders: a state read for an earlier open (a close's last word, a
/// re-read under the scope before) never reaches the panel, so it neither spends the focus nor
/// blanks the row; the first state of this open with a device opens the detail. The bus going
/// down (untagged) still reaches it.
#[test]
fn only_a_state_read_for_this_open_reaches_the_panel() {
    let t = Instant::now();
    let bar = Bar::new(BarConfig::default());
    let live = quick::live(&bar, quick::DndRead::default());
    let rescan = quick::run(&["nmcli", "device", "wifi", "rescan"], "wifi rescan");
    let current = Some(7);
    let mut q = Quick::new(Focus::Wifi, &live, vec![], None, [None, None], 20);
    assert_eq!(panel_wifi(&mut q, &live, Some(6), None, current, t), None, "the close's None, queued: dropped");
    assert_eq!(panel_wifi(&mut q, &live, Some(6), Some(wifi_around()), current, t), None, "the open before's: dropped");
    assert!(q.wifi.awaiting && q.wifi.state.is_none(), "nothing taken");
    let news = panel_wifi(&mut q, &live, Some(7), Some(wifi_around()), current, t).expect("this open's");
    assert_eq!(news.into_action(), rescan, "the detail opened");
    assert!(q.wifi.open && q.selected == Row::Wifi);
    let mut q = Quick::new(Focus::Wifi, &live, vec![], None, [None, None], 20);
    panel_wifi(&mut q, &live, Some(7), Some(wifi_around()), current, t);
    assert_eq!(panel_wifi(&mut q, &live, Some(6), None, current, t), None, "delivered after the reopen: dropped");
    assert!(q.wifi.open && q.wifi.shows(), "never blanked by it");
    assert!(panel_wifi(&mut q, &live, None, None, current, t).is_some(), "the bus down: the panel hears it");
    assert!(!q.wifi.shows());
    let mut q = Quick::new(Focus::Wifi, &live, vec![], None, [None, None], 20);
    assert!(panel_wifi(&mut q, &live, Some(3), Some(wifi_around()), None, t).is_some(), "no tap: nothing to tell apart");
}

/// An attempt whose saved list was unknown when it began can never clean up,
/// so it is not followed after the panel (no rules, reads or timer for nothing).
#[test]
fn an_attempt_that_cannot_clean_up_is_not_followed() {
    let t = Instant::now();
    let mut q = panel_with_the_wifi_detail_on("Cafe-Libre");
    if let Some(d) = q.wifi.state.as_mut().and_then(|s| s.device.as_mut()) {
        d.saved = None;
    }
    let QuickAction::Run { .. } = q.wifi.key(&QuickConfig::default(), Key::Enter, t) else { panic!("an open network") };
    assert!(q.wifi.attempt.as_ref().is_some_and(|a| a.creates && a.known.is_none()), "{:?}", q.wifi.attempt);
    assert!(WifiFollow::leaving(&mut q.wifi).is_none(), "nothing it could delete: not followed");
    let mut q = panel_with_the_wifi_detail_on("Cafe-Libre");
    q.wifi.key(&QuickConfig::default(), Key::Enter, t);
    assert!(WifiFollow::leaving(&mut q.wifi).is_some(), "the saved list known: followed");
}

/// A sink with this node id and label.
fn a_sink(id: u32, label: &str, default: bool) -> Sink {
    Sink { id, label: label.into(), default }
}

/// A volume of this level, as the sound state carries it.
#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn a_volume(percent: u8, muted: bool) -> Option<Volume> {
    Some(Volume { percent, muted })
}

/// Without the `osd` module the sound thread publishes the sink's
/// volume only, so the bar never heard of the microphone; the state read at open (the panel's
/// scope) shows it, muted, at once — never a stale or missing Mic row.
#[test]
fn the_state_read_at_open_shows_a_microphone_the_bar_never_heard_of() {
    let mut config = BarConfig::default();
    config.modules.retain(|m| *m != ModuleId::Osd);
    let mut bar = Bar::new(config);
    bar.apply(Msg::Sound(Some(SoundState { sink: a_volume(84, false), ..SoundState::default() })));
    let opened = SoundState {
        sink: a_volume(84, false),
        source: a_volume(60, true),
        sinks: Some(vec![a_sink(99, "Speaker", false), a_sink(122, "AG06", true)]),
        ..SoundState::default()
    };
    let (sinks, _, redraw) = opened_sound(&mut bar, opened);
    assert_eq!(sinks.len(), 2, "the list goes to the panel");
    assert!(!redraw, "the bar draws the sink alone: unchanged");
    let live = quick::live(&bar, quick::DndRead::default());
    assert_eq!(live.sound.and_then(|s| s.source), a_volume(60, true), "the microphone, muted");
    assert_eq!(live.sound.and_then(|s| s.sinks.as_ref()), None, "the bar never keeps a list");
    let q = Quick::new(Focus::Sound, &live, sinks, None, [None, None], 20);
    assert!(shown(&live, &q).contains(&Row::Mic), "{:?}", shown(&live, &q));
}

/// pw-dump going while the outputs detail is open empties the panel's list,
/// so the detail closes and Enter never sends a `set-default` to a dead node id.
#[test]
fn a_pw_dump_outage_closes_the_outputs_detail() {
    let mut bar = Bar::new(BarConfig::default());
    bar.apply(Msg::Sound(Some(SoundState { sink: a_volume(64, false), ..SoundState::default() })));
    let sinks = vec![a_sink(99, "Speaker", false), a_sink(122, "AG06", true)];
    let mut q = Quick::new(Focus::Sound, &quick::live(&bar, quick::DndRead::default()), sinks, None, [None, None], 20);
    let now = Instant::now();
    assert_eq!(q.key(&quick::live(&bar, quick::DndRead::default()), Key::Enter, false, now), QuickAction::Redraw);
    assert!(q.detail, "the outputs detail is open");
    let mut down = Msg::Sound(None);
    if let Some(s) = taken_sinks(&mut down) {
        q.set_sinks(s);
    }
    bar.apply(down);
    let live = quick::live(&bar, quick::DndRead::default());
    q.fit(&live); // quick_refresh, after the message
    assert!(!q.detail, "the detail closed");
    let enter = q.key(&live, Key::Enter, false, now);
    assert!(
        !matches!(&enter, QuickAction::Run { argv, .. } if argv.iter().any(|a| a == "set-default")),
        "no set-default after the outage: {enter:?}"
    );
    let mut other = Msg::Profile(None);
    assert_eq!(taken_sinks(&mut other), None, "only a sound message carries a list");
}

/// A verb within TOGGLE_DEBOUNCE of a verb's open is ignored; past it, or
/// with the panel opened by a click, it closes the panel.
#[test]
fn a_verb_right_after_the_verb_opened_the_panel_is_debounced() {
    use crate::shell::debounce::TOGGLE_DEBOUNCE;
    use std::time::Duration;
    let t = Instant::now();
    assert!(verb_debounced(Some(t), t + Duration::from_millis(100)), "the same press, re-fired");
    assert!(!verb_debounced(Some(t), t + TOGGLE_DEBOUNCE), "past the window: a real toggle");
    assert!(!verb_debounced(Some(t), t + Duration::from_millis(300)));
    assert!(!verb_debounced(None, t), "opened by a click: never debounced");
}

/// After a pw-dump outage the tap reads an empty model (`sinks: Some([])`, no sink, no source):
/// the bar keeps what it has (Down), and the panel gets no sound row.
#[test]
fn an_empty_model_at_open_leaves_the_bar_alone() {
    let mut bar = Bar::new(BarConfig::default());
    bar.apply(Msg::Sound(None));
    let (sinks, _, redraw) = opened_sound(&mut bar, SoundState { sinks: Some(vec![]), ..SoundState::default() });
    assert!(sinks.is_empty() && !redraw);
    let live = quick::live(&bar, quick::DndRead::default());
    assert!(live.sound.is_none(), "still down");
    let q = Quick::new(Focus::Sound, &live, sinks, None, [None, None], 20);
    let rows = shown(&live, &q);
    assert!(!rows.contains(&Row::Volume) && !rows.contains(&Row::Mic), "{rows:?}");
}

/// Bureau-Test (WPA2) and Cafe-Libre, Labo-Test (open) around, the device disconnected, no
/// profile saved (fictional networks).
fn wifi_around() -> WifiState {
    use alpheus_sources::network::wifi::access_point::AccessPoint;
    use alpheus_sources::network::wifi::security::Security;
    use alpheus_sources::network::wifi::wifi_device::WifiDevice;
    let ap = |s: &str, security| AccessPoint { ssid: s.as_bytes().to_vec(), strength: 60, security };
    WifiState {
        enabled: true,
        device: Some(WifiDevice {
            state: 30,
            active: None,
            active_uuid: None,
            access_points: Some(vec![ap("Bureau-Test", Security::Psk), ap("Cafe-Libre", Security::Open), ap("Labo-Test", Security::Open)]),
            saved: Some(vec![]),
        }),
        stale: false,
    }
}

/// A panel with the Wi-Fi detail open on `wifi_around`, `ssid` picked.
fn panel_with_the_wifi_detail_on(ssid: &str) -> Quick {
    let bar = Bar::new(BarConfig::default());
    let mut q = Quick::new(Focus::Top, &quick::live(&bar, quick::DndRead::default()), vec![], None, [None, None], 20);
    q.wifi = Wifi { state: Some(wifi_around()), ..Wifi::default() };
    q.wifi.open_detail();
    q.wifi.pick = Pick::Network(ssid.as_bytes().to_vec());
    q
}

const ASK: &str = "nmcli --ask device wifi connect Bureau-Test";

/// `q` with the field open on Bureau-Test, `fake-pass` typed, Enter pressed: the RunSecret.
fn type_the_password_and_press_enter(q: &mut Quick, t: Instant) -> (Vec<String>, String) {
    let c = QuickConfig::default();
    q.wifi.key(&c, Key::Enter, t);
    for ch in "fake-pass".chars() {
        q.wifi.key(&c, Key::Char(ch), t);
    }
    match q.wifi.key(&c, Key::Enter, t) {
        QuickAction::RunSecret { argv, what } => (argv, what),
        other => panic!("not sent: {other:?}"),
    }
}

/// The password goes to nmcli's standard input with a newline, never in
/// its arguments; the field closes. An `Io` error may come after nmcli started: the attempt stays.
#[test]
fn the_password_is_handed_on_stdin_and_the_field_closes() {
    let t = Instant::now();
    let fake = FakeExecutor::new();
    fake.ok(ASK, "");
    let mut q = panel_with_the_wifi_detail_on("Bureau-Test");
    let (argv, what) = type_the_password_and_press_enter(&mut q, t);
    assert_eq!(quick_spawn_secret(&fake, &mut q, &argv, &what), Some("quick: wifi connect (password)".into()));
    assert_eq!(fake.inputs(), [(ASK.to_string(), b"fake-pass\n".to_vec())]);
    assert_eq!(fake.calls(), [ASK]);
    assert!(q.wifi.field.is_none() && q.wifi.password().is_none(), "the field closed, wiped");
    assert!(q.wifi.attempt.is_some(), "followed");
    let fake = FakeExecutor::new();
    fake.respond(ASK, Err(ExecError::Io("Broken pipe".into())));
    let mut q = panel_with_the_wifi_detail_on("Bureau-Test");
    let (argv, what) = type_the_password_and_press_enter(&mut q, t);
    let line = quick_spawn_secret(&fake, &mut q, &argv, &what).unwrap_or_default();
    assert!(!line.contains("fake-pass"), "{line}");
    assert_eq!(line, "quick: wifi connect (password) could not start or take its input (io)", "no program, no error text");
    assert!(q.wifi.field.is_none() && q.wifi.attempt.is_some(), "maybe started: the attempt stays, never retried");
}

/// nmcli not found never started anything: the attempt ends at once (nothing
/// to follow, no false timeout), and Enter on another network acts.
#[test]
fn an_nmcli_never_started_ends_the_attempt_at_once() {
    let (t, c) = (Instant::now(), QuickConfig::default());
    let fake = FakeExecutor::new();
    let mut q = panel_with_the_wifi_detail_on("Bureau-Test");
    let (argv, what) = type_the_password_and_press_enter(&mut q, t);
    let line = quick_spawn_secret(&fake, &mut q, &argv, &what).unwrap_or_default();
    assert_eq!(line, "quick: wifi connect (password) could not start or take its input (not found)");
    assert!(!line.contains("nmcli"), "never the program: {line}");
    assert!(q.wifi.attempt.is_none() && q.wifi.deadline().is_none(), "no attempt, no timer");
    assert!(WifiFollow::leaving(&mut q.wifi).is_none(), "nothing to follow");
    q.wifi.pick = Pick::Network(b"Cafe-Libre".to_vec());
    let open = q.wifi.key(&c, Key::Enter, t);
    assert!(matches!(&open, QuickAction::Run { what, .. } if what == "wifi connect (open)"), "{open:?}");
    let QuickAction::Run { argv, what } = open else { return };
    assert_eq!(spawn_logged(&fake, Some(&mut q), &argv, &what), None, "logged once per open");
    assert!(q.wifi.attempt.is_none(), "an open network's nmcli not found: ended too");
    q.wifi.pick = Pick::Network(b"Labo-Test".to_vec());
    assert!(matches!(q.wifi.key(&c, Key::Enter, t), QuickAction::Run { .. }), "and the next one acts");
    let fake = FakeExecutor::new();
    fake.respond("nmcli device wifi connect Labo-Test", Err(ExecError::Io("busy".into())));
    let mut q = panel_with_the_wifi_detail_on("Labo-Test");
    let QuickAction::Run { argv, what } = q.wifi.key(&c, Key::Enter, t) else { panic!("an open network") };
    spawn_logged(&fake, Some(&mut q), &argv, &what);
    assert!(q.wifi.attempt.is_some(), "Io: maybe started, kept");
}

/// A Bluetooth headset on its Hi-Fi profile.
#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn a_bluetooth_headset() -> Option<Headset> {
    Some(Headset { device: 61, label: "CasqueBT".into(), active: alpheus_sources::sound::headset_mode::HeadsetMode::HiFi, hifi: 1, mic: 3 })
}

/// The headset goes to the open panel, never the bar.
#[test]
fn the_headset_goes_to_the_panel_never_the_bar() {
    let mut bar = Bar::new(BarConfig::default());
    let (_, headset, _) =
        opened_sound(&mut bar, SoundState { sink: a_volume(40, false), headset: a_bluetooth_headset(), ..SoundState::default() });
    assert_eq!(headset, a_bluetooth_headset());
    assert_eq!(quick::live(&bar, quick::DndRead::default()).sound.and_then(|s| s.headset.clone()), None, "the bar keeps none");
    let mut m = Msg::Sound(Some(SoundState { headset: a_bluetooth_headset(), sinks: Some(vec![]), ..SoundState::default() }));
    assert_eq!(taken_headset(&mut m), Some(a_bluetooth_headset()));
    assert!(matches!(&m, Msg::Sound(Some(s)) if s.headset.is_none()), "taken out of the message");
    let mut base = Msg::Sound(Some(SoundState { headset: a_bluetooth_headset(), ..SoundState::default() }));
    assert_eq!(taken_headset(&mut base), None, "a base-scope message says nothing of the headset");
    assert!(matches!(&base, Msg::Sound(Some(s)) if s.headset.is_none()), "and still never keeps one");
    let l = quick::live(&bar, quick::DndRead::default());
    let mut q = Quick::new(Focus::Sound, &l, Vec::new(), None, [None, None], 20);
    q.set_headset(a_bluetooth_headset());
    if let Some(h) = taken_headset(&mut base) {
        q.set_headset(h);
    }
    assert_eq!(q.headset, a_bluetooth_headset(), "a stale base-scope message never wipes the panel's row");
    assert_eq!(taken_headset(&mut Msg::Sound(None)), Some(None), "pw-dump gone: the row goes");
    assert_eq!(taken_headset(&mut Msg::Profile(None)), None, "only a sound message carries one");
}

use crate::features::quick::bt_app::tests::{HCI0, bar_bt_on, bt_view};
use alpheus_sources::bluetooth::bt_scope::BtScope;

/// A Bluetooth view goes to the open panel; the message left for the
/// bar carries nothing.
#[test]
fn a_bt_message_goes_to_the_panel_and_leaves_nothing_for_the_bar() {
    let mut m = Msg::Bt { open: Some(2), state: Some(bt_view()) };
    assert_eq!(taken_bt(&mut m), Some((Some(2), Some(bt_view()))));
    assert_eq!(m, Msg::Bt { open: Some(2), state: None }, "emptied");
    assert_eq!(taken_bt(&mut Msg::Bt { open: None, state: None }), Some((None, None)), "the bus down: heard too");
    assert_eq!(taken_bt(&mut Msg::Wifi { open: Some(2), state: None }), None, "only a Bluetooth message");
}

#[test]
fn only_a_view_read_for_this_open_reaches_the_panel() {
    let (t, bar) = (Instant::now(), bar_bt_on());
    let live = quick::live(&bar, quick::DndRead::default());
    let mut q = Quick::new(Focus::Top, &live, vec![], None, [None, None], 20);
    assert_eq!(panel_bt(&mut q, &live, Some(6), Some(bt_view()), Some(7), t), None, "the open before's: dropped");
    assert!(q.bt.view.is_none());
    assert!(panel_bt(&mut q, &live, Some(7), Some(bt_view()), Some(7), t).is_some());
    assert_eq!(q.bt.view, Some(bt_view()));
    assert_eq!(panel_bt(&mut q, &live, Some(6), None, Some(7), t), None, "a close's None, queued: dropped");
    assert!(q.bt.view.is_some(), "never blanked by it");
    assert!(panel_bt(&mut q, &live, None, None, Some(7), t).is_some(), "the bus down (untagged): heard");
    assert!(q.bt.view.is_none());
    assert!(panel_bt(&mut q, &live, Some(3), Some(bt_view()), None, t).is_some(), "no tap: nothing to tell apart");
}

#[test]
fn the_bluetooth_scope_follows_the_panel() {
    let bar = bar_bt_on();
    let live = quick::live(&bar, quick::DndRead::default());
    assert_eq!(bt_scope_for(None, true), BtScope::Closed);
    let mut q = Quick::new(Focus::Top, &live, vec![], None, [None, None], 20);
    assert_eq!(bt_scope_for(Some(&q), false), BtScope::Closed, "no row: nothing read");
    assert_eq!(bt_scope_for(Some(&q), true), BtScope::Row);
    q.bt.open_detail();
    assert_eq!(bt_scope_for(Some(&q), true), BtScope::Detail);
}

/// BlueZ restarting with the detail open.
#[test]
fn bluez_restarting_closes_the_detail_and_lets_the_connection_go() {
    use crate::features::quick::bt_app::{adapter_seen, connection_wanted, opens_for};
    let (t, bar) = (Instant::now(), bar_bt_on());
    let live = quick::live(&bar, quick::DndRead::default());
    let mut q = Quick::new(Focus::Bluetooth, &live, vec![], None, [None, None], 20);
    panel_bt(&mut q, &live, Some(3), Some(bt_view()), Some(3), t).expect("this open's");
    assert!(q.bt.open && adapter_seen(&q) && connection_wanted(Some(&q), 0));
    panel_bt(&mut q, &live, Some(3), None, Some(3), t).expect("BlueZ gone: heard");
    assert!(!q.bt.open, "the detail closed");
    assert!(!adapter_seen(&q) && !connection_wanted(Some(&q), 0));
    assert!(!opens_for(&q.bt_leaving(), adapter_seen(&q)), "nothing reopened toward the old owner");
    let late = quick::bt::order::BtOrder::Call(alpheus_sources::bluetooth::act::act_call::ActCall::StopDiscovery { adapter: HCI0.into() });
    assert!(!opens_for(&[late], adapter_seen(&q)), "nor by a call still made before the new owner shows");
    panel_bt(&mut q, &live, Some(3), Some(bt_view()), Some(3), t).expect("the new owner");
    assert!(adapter_seen(&q) && shown(&live, &q).contains(&Row::Bluetooth), "the row back");
}

/// As the D-Bus thread reports it: BlueZ gone reads as a view with no adapter
/// (`BtState::Absent`), the bus down as None; either lets the acting connection go before the
/// panel's orders, a view of an earlier open never does.
#[test]
fn a_view_without_an_adapter_of_this_open_lets_the_connection_go() {
    let no_adapter = BtView { adapter: None, ..bt_view() };
    assert!(bluez_left(Some(3), None, Some(3)), "BlueZ's view gone");
    assert!(bluez_left(Some(3), Some(&no_adapter), Some(3)), "BlueZ gone: an empty view");
    assert!(bluez_left(None, None, Some(3)), "the bus down");
    assert!(!bluez_left(Some(3), Some(&bt_view()), Some(3)), "an adapter: kept");
    assert!(!bluez_left(Some(2), None, Some(3)), "an earlier open's close: kept");
}

#[test]
fn a_do_not_disturb_choice_becomes_the_request_the_command_line_sends() {
    use alpheus_common::dnd::choices::DndChoice;

    use alpheus_common::launcher_ipc::verbs::dnd::DndVerb;
    use alpheus_common::launcher_ipc::verbs::dnd_end::DndEnd;
    let now = 1_800_000_000;
    let at = (8, 0);
    assert_eq!(dnd_request(DndChoice::Off, at, now), Some(Request::Dnd(DndVerb::Off)));
    assert_eq!(dnd_request(DndChoice::For(1800), at, now), Some(Request::DndOn(DndEnd::For(1800))));
    assert_eq!(dnd_request(DndChoice::Untimed, at, now), Some(Request::Dnd(DndVerb::On)));
    let Some(Request::DndOn(DndEnd::Until(t))) = dnd_request(DndChoice::Until, at, now) else { panic!("until") };
    let t = t as i64;
    assert!(now < t && t <= now + 90_000, "{} s ahead", t - now);
    let local = alpheus_base::sys::clock::LocalTime::from_epoch(t);
    assert_eq!((u32::from(local.hour), u32::from(local.minute)), at, "the end falls on the configured wall-clock time");
}

fn vpn_around() -> VpnState {
    use alpheus_sources::network::vpn::vpn_kind::VpnKind;
    use alpheus_sources::network::vpn::vpn_profile::VpnProfile;
    use alpheus_sources::network::vpn::vpn_state::VpnState;
    VpnState {
        profiles: vec![VpnProfile {
            uuid: "00000000-0000-4000-8000-000000000001".into(),
            name: "VPN-Test-1".into(),
            kind: VpnKind::Plugin,
            last_used: 1,
            asks: false,
        }],
        active: vec![],
    }
}

/// As for the Wi-Fi: a VPN state read for an earlier open never reaches the panel.
#[test]
fn a_vpn_state_of_an_earlier_open_is_dropped() {
    let t = Instant::now();
    let bar = Bar::new(BarConfig::default());
    let live = quick::live(&bar, quick::DndRead::default());
    let current = Some(7);
    let mut q = Quick::new(Focus::Vpn, &live, vec![], None, [None, None], 20);
    assert_eq!(panel_vpn(&mut q, &live, Some(6), Some(vpn_around()), current, t), None, "the open before's: dropped");
    assert_eq!(panel_vpn(&mut q, &live, Some(6), None, current, t), None, "the close's None: dropped");
    assert!(q.vpn.awaiting && q.vpn.state.is_none(), "nothing taken");
    let news = panel_vpn(&mut q, &live, Some(7), Some(vpn_around()), current, t).expect("this open's");
    assert_eq!(news.into_action(), QuickAction::Redraw, "the detail opened");
    assert!(q.vpn.open && q.selected == Row::Vpn);
    assert!(panel_vpn(&mut q, &live, None, None, current, t).is_some(), "the bus down: the panel hears it");
    assert!(!q.vpn.shows());
}

/// A bar message's VPN state is taken out of it, with its open (the bar never keeps one).
#[test]
fn the_vpn_state_is_taken_out_of_the_message() {
    let mut m = Msg::Vpn { open: Some(4), state: Some(vpn_around()) };
    assert_eq!(taken_vpn(&mut m).map(|(open, s)| (open, s.is_some())), Some((Some(4), true)));
    assert!(matches!(m, Msg::Vpn { state: None, .. }));
    assert!(taken_vpn(&mut Msg::Wifi { open: None, state: None }).is_none());
}

/// An nmcli that never started (not found) ends the VPN attempt at once, as for a Wi-Fi one; another
/// error (it may have started) keeps it.
#[test]
fn an_nmcli_never_started_ends_the_vpn_attempt() {
    let t = Instant::now();
    let bar = Bar::new(BarConfig::default());
    let live = quick::live(&bar, quick::DndRead::default());
    let up = |q: &mut Quick| {
        let uuid = "00000000-0000-4000-8000-000000000001";
        let QuickAction::Run { argv, what } = q.vpn.enter(uuid, t) else { panic!("a profile up") };
        (argv, what)
    };
    let mut q = Quick::new(Focus::Vpn, &live, vec![], None, [None, None], 20);
    q.set_vpn(Some(vpn_around()), t);
    let (argv, what) = up(&mut q);
    assert!(q.vpn.attempt.is_some());
    let line = spawn_logged(&FakeExecutor::new(), Some(&mut q), &argv, &what).unwrap_or_default();
    assert_eq!(line, "quick: vpn up could not start (not found)");
    assert!(!line.contains("nmcli"), "never the program: {line}");
    assert!(q.vpn.attempt.is_none() && q.vpn.failed.is_none(), "ended at once, no `failed` mark");
    let fake = FakeExecutor::new();
    fake.respond(&argv.join(" "), Err(ExecError::Io("busy".into())));
    let mut q = Quick::new(Focus::Vpn, &live, vec![], None, [None, None], 20);
    q.set_vpn(Some(vpn_around()), t);
    let (argv, what) = up(&mut q);
    spawn_logged(&fake, Some(&mut q), &argv, &what);
    assert!(q.vpn.attempt.is_some(), "Io: maybe started, kept");
}

/// A panel's transient VPN state (attempt, `failed`, the focus asked for) leaves with it: the next
/// open starts clean (the panel is built per open; no follower outlives it, unlike the Wi-Fi's).
#[test]
fn a_new_panel_starts_with_no_vpn_attempt() {
    let t = Instant::now();
    let bar = Bar::new(BarConfig::default());
    let live = quick::live(&bar, quick::DndRead::default());
    let mut q = Quick::new(Focus::Top, &live, vec![], None, [None, None], 20);
    q.set_vpn(Some(vpn_around()), t);
    q.vpn.enter("00000000-0000-4000-8000-000000000001", t);
    q.vpn.failed = Some(("x".into(), t));
    assert!(q.vpn.attempt.is_some());
    drop(q);
    let q = Quick::new(Focus::Top, &live, vec![], None, [None, None], 20);
    assert!(q.vpn.attempt.is_none() && q.vpn.failed.is_none() && !q.vpn.awaiting && !q.vpn.open);
}

/// The panel's session rows (`RunAndClose`) start in their own scope under systemd's user manager:
/// a locker lives as long as the lock and must outlive the daemon's control group. Bare without it,
/// and the program is looked up first (`systemd-run` would hide a missing one).
#[test]
fn a_session_row_runs_in_its_own_scope_when_systemd_is_there() {
    use std::os::unix::fs::PermissionsExt;
    let dir = alpheus_common::temp_path::TempPath::new("quick-scope");
    let rt = dir.join("rt");
    std::fs::create_dir_all(rt.join("systemd")).unwrap();
    std::fs::write(dir.join("alpheus-lock"), "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(dir.join("alpheus-lock"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let dirs = [dir.to_path_buf()];
    let argv = vec!["alpheus-lock".to_string()];
    let fake = FakeExecutor::new();
    fake.ok("alpheus-lock", "");
    assert_eq!(spawn_logged_scoped(&fake, &rt, &dirs, None, &argv, "lock"), Some("quick: lock".into()));
    assert_eq!(fake.calls(), ["alpheus-lock"], "no private socket: bare");
    std::fs::write(rt.join("systemd/private"), "").unwrap();
    let scoped = format!("{} alpheus-lock", alpheus_common::exec::scope::SYSTEMD_RUN.join(" "));
    let fake = FakeExecutor::new();
    fake.ok(&scoped, "");
    assert_eq!(spawn_logged_scoped(&fake, &rt, &dirs, None, &argv, "lock"), Some("quick: lock".into()));
    assert_eq!(fake.calls(), [scoped]);
    let fake = FakeExecutor::new();
    let line = spawn_logged_scoped(&fake, &rt, &[], None, &argv, "lock");
    assert_eq!(line, Some("quick: lock could not start (not found)".into()));
    assert!(fake.calls().is_empty(), "a missing program is never handed to systemd-run");
}

/// With no panel, the Wi-Fi tap reads only a followed attempt's detail; the VPN tap reads nothing.
#[test]
fn the_taps_follow_the_panel_and_the_followed_attempt_when_there_is_none() {
    let popup = Popups::new(None, false);
    let mut quick = QuickApp::new();
    quick.wifi_tap = Some(Arc::new(WifiTap::new().unwrap()));
    quick.vpn_tap = Some(Arc::new(alpheus_sources_dbus::nm::vpn::vpn_tap::VpnTap::new().unwrap()));
    quick.wifi_tap.as_ref().unwrap().set(WifiScope::Row);
    quick.vpn_tap.as_ref().unwrap().set(VpnScope::Row);
    quick.wifi_sync(&popup);
    quick.vpn_sync(&popup);
    assert_eq!(quick.wifi_tap.as_ref().unwrap().scope(), WifiScope::Closed, "no panel, no attempt: nothing read");
    assert_eq!(quick.vpn_tap.as_ref().unwrap().scope(), VpnScope::Closed);
    quick.wifi_follow = Some(WifiFollow::new(Attempt::new(b"Cafe-Libre", true, None, Instant::now())));
    quick.wifi_sync(&popup);
    assert_eq!(quick.wifi_tap.as_ref().unwrap().scope(), WifiScope::Detail, "a followed attempt: its detail");
}

/// A panel opened with no attempt to resume asks for nothing; one that cannot take it leaves it.
#[test]
fn a_resume_without_a_panel_keeps_the_followed_attempt() {
    let mut popup = Popups::new(None, false);
    let mut quick = QuickApp::new();
    assert_eq!(quick.resume(&mut popup), QuickAction::Nothing);
    quick.wifi_follow = Some(WifiFollow::new(Attempt::new(b"Cafe-Libre", true, None, Instant::now())));
    assert_eq!(quick.resume(&mut popup), QuickAction::Nothing);
    assert!(quick.wifi_follow.is_some(), "no panel to take it: still followed");
}

/// The answer `Opened` reads the ask in flight: with none, nothing starts (a stray answer must not
/// log a panel or arm anything); with one, its bookkeeping is taken once and only a verb's open is
/// debounced.
#[test]
fn the_opened_answer_takes_the_ask_in_flight_once() {
    let mut popups = Popups::new(None, false);
    let mut quick = QuickApp::new();
    assert!(quick.opened(&mut popups).is_none(), "no ask in flight: nothing starts");
    assert!(quick.verb_opened.is_none());
    quick.opening = Some((true, "sound".into()));
    assert!(quick.opened(&mut popups).is_some(), "the ask in flight: the resume's action is handed back");
    assert!(quick.verb_opened.is_some(), "a verb's open is debounced");
    assert!(quick.opened(&mut popups).is_none(), "taken once");
    quick.opening = Some((false, "wifi".into()));
    quick.opened(&mut popups);
    assert!(quick.verb_opened.is_none(), "a click's open has no verb press to repeat");
}

/// The Shield row's ask repaints the panel when it did not move the view (a view that moved is
/// repainted by Shield's own `Publish`, so a second repaint would only draw twice).
#[test]
fn a_shield_ask_repaints_only_when_the_view_did_not_move() {
    use alpheus_vocab::shield::shield_view::ShieldView;
    let view = |state| Some(ShieldView { state, switching: false, failed_until: None, can_list: true, can_allow: true });
    let check = |name: &str, before, now, expected: Out| assert_eq!(Out::after_shield(before, now), expected, "{name}");
    check("same view", view(Some(true)), view(Some(true)), Out::Refresh);
    check("no Shield at all", None, None, Out::Refresh);
    check("the mode came on", view(Some(false)), view(Some(true)), Out::Nothing);
    check("the view appeared", None, view(Some(true)), Out::Nothing);
}

/// The chain of a mapped `Out` goes on while an arm asks something; the read of the blocked devices
/// is only said once an arm asked nothing, so an ask is never swallowed by the read.
#[test]
fn the_chain_keeps_an_ask_and_ends_with_nothing_without_a_panel() {
    let quick = QuickApp::new();
    let mut popup = Popups::new(None, false);
    assert_eq!(quick.then(Out::Refresh, &mut popup), Out::Refresh);
    assert_eq!(quick.then(Out::ToggleDnd, &mut popup), Out::ToggleDnd);
    assert_eq!(quick.then(Out::Nothing, &mut popup), Out::Nothing, "no panel, no read");
}

/// The panel's read of do-not-disturb, built from the mode's own state as the wiring does.
mod dnd_end {
    use super::{Bar, Live, dnd_read, quick};
    use alpheus_base::sys::clock::LocalTime;

    /// The panel's read of the bar with the mode's own do-not-disturb state, as the wiring builds it.
    fn live<'a>(bar: &'a Bar, dnd: &alpheus_notify::dnd::Dnd) -> Live<'a> {
        quick::live(bar, dnd_read(dnd))
    }

    #[test]
    fn live_works_out_the_local_end_of_a_timed_dnd() {
        use alpheus_notify::dnd::Dnd;
        let bar = Bar::new(alpheus_config::bar::bar_config::BarConfig::default());
        let until = 1_800_000_000u64;
        let lt = LocalTime::from_epoch(until as i64);
        let timed = Dnd { on: true, until: Some(until), by_sharing: false };
        let l = live(&bar, &timed);
        assert_eq!(l.dnd, Some(true));
        assert_eq!(l.dnd_end, Some((lt.hour, lt.minute)));
        assert_eq!(live(&bar, &Dnd { on: false, ..timed }).dnd_end, None, "off: no end");
        assert_eq!(live(&bar, &Dnd { by_sharing: true, ..timed }).dnd_end, None, "sharing: no end");
        assert_eq!(live(&bar, &Dnd::user(true)).dnd_end, None, "untimed: no end");
    }
}

/// The radios' switches read at open, on a panel the wiring's own state opens.
mod airplane_at_open {
    use crate::features::quick::app;
    use alpheus_bar::state::bar::Bar;
    use alpheus_common::radios::rfkill::airplane::Airplane;
    use alpheus_config::{bar::bar_config::BarConfig, panels::quick_config::QuickConfig};
    use alpheus_quick::layout::row::{Row, shown};
    use alpheus_quick::panel::focus::Focus;
    use alpheus_quick::panel::live::Live;
    use alpheus_quick::panel::quick::Quick;

    /// The bar as it starts, read as the panel reads it.
    struct World {
        bar: Bar,
    }

    impl World {
        fn full() -> World {
            World { bar: Bar::new(BarConfig::default()) }
        }

        fn live(&self) -> Live<'_> {
            alpheus_quick::panel::live::live(&self.bar, alpheus_quick::panel::dnd_read::DndRead::default())
        }
    }

    fn panel_opened_on(w: &World, focus: Focus) -> Quick {
        Quick::new(focus, &w.live(), vec![], None, [None, None], 40)
    }

    #[test]
    fn airplane_off_reads_nothing() {
        let root = std::env::temp_dir().join(format!("alpheus-{}-quick-rfkill", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let d = root.join("rfkill0");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("type"), "wlan\n").unwrap();
        std::fs::write(d.join("soft"), "0\n").unwrap();
        std::fs::write(d.join("hard"), "0\n").unwrap();
        let mut c = QuickConfig { rfkill_dir: root.clone(), ..QuickConfig::default() };
        assert_eq!(app::airplane_at_open(&c), Some(Airplane::Off), "the radio read");
        c.airplane = false;
        assert_eq!(app::airplane_at_open(&c), None, "airplane = false: nothing read, no row");
        let _ = std::fs::remove_dir_all(&root);
        let w = World::full();
        let l = w.live();
        let mut q = panel_opened_on(&w, Focus::Top);
        q.set_airplane(app::airplane_at_open(&c));
        assert!(!shown(&l, &q).contains(&Row::Airplane));
    }
}

/// The Bluetooth connection of a quick app that opened nothing.
mod bt_quiet {
    use crate::features::quick::app;

    /// Nothing open, nothing let go: `bt_forget` and `bt_close` on a quick app with no connection do
    /// nothing (no source, no `UnregisterAgent` out of nowhere). A smoke check; the real guard is
    /// `guardrails_quick_bt.rs`.
    #[test]
    fn nothing_open_nothing_let_go() {
        let mut quick = app::QuickApp::new();
        assert!(!quick.bt_forget(None), "nothing was open: nothing let go");
        quick.bt_close(None);
        assert!(!quick.bt_forget(None), "closing a quiet app opened nothing");
    }
}
