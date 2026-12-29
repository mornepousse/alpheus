//! Tests of the shared `App` (`mod.rs`): the worker's answers, the refresh rule, the focus, the
//! sliders and toggles, the palette and the toasts. No terminal, no worker thread: each test calls
//! the methods and passes the time it wants.

use crate::app::center::tabs::home;
use crate::app::center::testing::*;
use crate::app::center::{App, STEP, TOAST_TTL};
use crate::backends::brightness;
use crate::backends::notifications::dnd_state::DndState;
use crate::config::Config;
use crate::input::keymap::Keymap;
use crate::look::theme::Theme;
use crate::run::worker::domain::Domain;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::intent::command::Command;
use crate::state::intent::command::palette_entries;
use crate::state::intent::external::External;
use crate::state::item::Item;
use crate::state::item::slider_id::SliderId;
use crate::state::item::toggle_id::ToggleId;
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use crate::state::overlay::asked::Asked;
use crate::state::overlay::confirm::Confirm;
use crate::state::overlay::palette::Palette;
use crate::state::search::Search;
use crate::state::tab::Tab;
use crate::ui::hit_map::HitMap;
use alpheus_common::backends::error::BackendError;
use alpheus_common::backends::network::status::NetStatus;
use alpheus_common::backends::power::action::PowerAction;
use alpheus_common::backends::power::session_commands::SessionCommands;
use alpheus_common::backends::sound::node_ref::NodeRef;
use alpheus_common::backends::sound::status::AudioStatus;
use alpheus_common::backends::sound::volume::Volume;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use std::collections::HashMap;
use std::time::{Duration, Instant};

fn later(ms: u64) -> Instant {
    Instant::now() + Duration::from_millis(ms)
}

#[test]
fn startup_requests_home() {
    let mut a = app();
    assert_eq!(a.tab, Tab::Home);
    assert_eq!(a.take_requests(), vec![Request::Refresh(Tab::Home.read_domains(&a.session))]);
    assert_eq!(a.data.volume, Loadable::Loading);
}

#[test]
fn updates() {
    let mut a = app();
    a.on_update(Update::Volume(Ok(Volume { percent: 40, muted: true })), Instant::now());
    a.on_update(Update::Brightness(Err(BackendError::Missing { tool: "brightnessctl".into() })), Instant::now());
    assert_eq!(a.data.volume, Loadable::Ready(Volume { percent: 40, muted: true }));
    assert_eq!(a.data.brightness, Loadable::Failed("brightnessctl not found".into()));
}

#[test]
fn display_read_ignored_during_a_setting() {
    use crate::app::center::testing::ready;
    let mut a = ready_app();
    a.on_update(Update::Displays(Ok(ready(Vec::new()))), Instant::now());
    assert_eq!(a.data.displays, Loadable::Ready(Vec::new()));
    a.send_op(Op::TryDisplays(alpheus_ipc::displays::plan::Plan::default()));
    a.on_update(Update::Displays(Ok(ready(alpheus_ipc::displays::testing::machine()))), Instant::now());
    assert_eq!(a.data.displays, Loadable::Ready(Vec::new()), "stale read ignored");
    a.on_update(Update::Displays(Err(BackendError::Daemon("the alpheus daemon is not running".into()))), Instant::now());
    assert_eq!(a.data.displays, Loadable::Ready(Vec::new()));
}

#[test]
fn optimistic_slider_and_request() {
    let mut a = ready_app();
    a.nudge_slider(SliderId::Volume, STEP);
    assert_eq!(a.slider_value(SliderId::Volume), Some(67));
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetVolume(NodeRef::DefaultSink, 67))]);
    a.nudge_slider(SliderId::Node(64), -STEP);
    assert_eq!(a.slider_value(SliderId::Node(64)), Some(70));
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetVolume(NodeRef::Id(64), 70))]);
}

#[test]
fn a_device_s_slider_moves_that_device_alone() {
    let mut a = ready_app();
    a.nudge_slider(SliderId::Node(64), -STEP);
    assert_eq!(a.slider_value(SliderId::Node(64)), Some(70));
    assert_eq!(a.slider_value(SliderId::Node(116)), Some(62), "the other output keeps its level");
}

#[test]
fn the_keep_awake_switch_flips_at_once() {
    let mut a = ready_app();
    a.run_command(Command::ToggleKeepAwake, Instant::now());
    assert_eq!(a.toggle_loadable(ToggleId::KeepAwake), Loadable::Ready(true));
}

#[test]
fn sliders_are_bounded() {
    let mut a = ready_app();
    a.set_slider(SliderId::Volume, 150);
    a.set_slider(SliderId::Brightness, -20);
    assert_eq!(
        a.take_requests(),
        vec![Request::Do(Op::SetVolume(NodeRef::DefaultSink, 100)), Request::Do(Op::SetBrightness(brightness::MIN_PERCENT))]
    );
}

#[test]
fn volume_above_100_is_never_lowered_by_plus() {
    let mut a = ready_app();
    a.data.volume = Loadable::Ready(Volume { percent: 120, muted: false });
    a.nudge_slider(SliderId::Volume, STEP);
    assert!(a.take_requests().is_empty(), "\"+\" does not bring 120 % down to 100 %");
    assert_eq!(a.slider_value(SliderId::Volume), Some(120));
    a.nudge_slider(SliderId::Volume, -STEP);
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetVolume(NodeRef::DefaultSink, 100))], "\"-\" clamps to 100");
    assert_eq!(a.slider_value(SliderId::Volume), Some(100));
    // Same rule for a device in the Sound tab.
    if let Loadable::Ready(st) = &mut a.data.audio {
        st.sinks[0].volume.percent = 130;
    }
    a.nudge_slider(SliderId::Node(64), STEP);
    assert!(a.take_requests().is_empty());
    a.nudge_slider(SliderId::Node(64), -STEP);
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetVolume(NodeRef::Id(64), 100))]);
}

#[test]
fn unknown_or_unchanged_slider_sends_nothing() {
    let mut a = app();
    a.take_requests();
    a.nudge_slider(SliderId::Volume, STEP);
    assert!(a.take_requests().is_empty());
    let mut a = ready_app();
    a.set_slider(SliderId::Volume, 62);
    assert!(a.take_requests().is_empty());
}

#[test]
fn optimistic_toggle() {
    let mut a = ready_app();
    a.toggle(ToggleId::Wifi, Instant::now());
    assert_eq!(a.toggle_loadable(ToggleId::Wifi), Loadable::Ready(false));
    a.toggle(ToggleId::KeepAwake, Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetWifi(false)), Request::Do(Op::ToggleKeepAwake { now_on: true })]);
}

fn net(wifi: bool) -> Update {
    Update::Network(Ok(NetStatus { wifi_enabled: wifi, active: Vec::new() }))
}

#[test]
fn stale_read_ignored_during_a_toggle() {
    let mut a = ready_app();
    a.toggle(ToggleId::Wifi, Instant::now());
    a.take_requests();
    // Read launched before the toggle: it carries the old state.
    a.on_update(net(true), Instant::now());
    assert_eq!(a.toggle_loadable(ToggleId::Wifi), Loadable::Ready(false), "the display stays optimistic");
    a.on_update(Update::Done(Op::SetWifi(false), Ok(())), Instant::now());
    // After the response, the next read is trusted.
    a.on_update(net(true), Instant::now());
    assert_eq!(a.toggle_loadable(ToggleId::Wifi), Loadable::Ready(true));
}

#[test]
fn other_domains_keep_being_read_during_a_toggle() {
    let mut a = ready_app();
    a.toggle(ToggleId::Wifi, Instant::now());
    a.on_update(Update::Dnd(Ok(DndState { on: true, until: None })), Instant::now());
    assert_eq!(a.toggle_loadable(ToggleId::Dnd), Loadable::Ready(true));
}

#[test]
fn two_toggles_wait_for_both_responses() {
    let mut a = ready_app();
    a.toggle(ToggleId::Wifi, Instant::now()); // → off
    a.toggle(ToggleId::Wifi, Instant::now()); // → on
    a.on_update(Update::Done(Op::SetWifi(false), Ok(())), Instant::now());
    a.on_update(net(false), Instant::now()); // read between the two actions
    assert_eq!(a.toggle_loadable(ToggleId::Wifi), Loadable::Ready(true));
    a.on_update(Update::Done(Op::SetWifi(true), Ok(())), Instant::now());
    a.on_update(net(true), Instant::now());
    assert_eq!(a.toggle_loadable(ToggleId::Wifi), Loadable::Ready(true));
    a.on_update(net(false), Instant::now());
    assert_eq!(a.toggle_loadable(ToggleId::Wifi), Loadable::Ready(false), "nothing pending any more");
}

#[test]
fn coalesced_slider_burst_does_not_lock_the_domain() {
    let mut a = ready_app();
    a.nudge_slider(SliderId::Brightness, STEP); // 25
    a.nudge_slider(SliderId::Brightness, STEP); // 30
    a.nudge_slider(SliderId::Brightness, STEP); // 35
    a.on_update(Update::Brightness(Ok(20)), Instant::now());
    assert_eq!(a.data.brightness, Loadable::Ready(35), "stale read ignored");
    // The thread coalesced the burst: two settings dropped, one done.
    a.on_update(Update::Superseded(Op::SetBrightness(25)), Instant::now());
    a.on_update(Update::Superseded(Op::SetBrightness(30)), Instant::now());
    a.on_update(Update::Done(Op::SetBrightness(35), Ok(())), Instant::now());
    a.on_update(Update::Brightness(Ok(40)), Instant::now());
    assert_eq!(a.data.brightness, Loadable::Ready(40), "the domain did not stay locked");
}

#[test]
fn default_volume_also_locks_the_audio_list() {
    let mut a = ready_app();
    a.nudge_slider(SliderId::Volume, STEP);
    a.on_update(Update::Audio(Ok(AudioStatus { sinks: Vec::new(), sources: Vec::new() })), Instant::now());
    assert_eq!(a.data.audio.ready().unwrap().sinks.len(), 2);
    a.on_update(Update::Done(Op::SetVolume(NodeRef::DefaultSink, 67), Ok(())), Instant::now());
    a.on_update(Update::Audio(Ok(AudioStatus { sinks: Vec::new(), sources: Vec::new() })), Instant::now());
    assert!(a.data.audio.ready().unwrap().sinks.is_empty());
}

#[test]
fn keep_awake_message_survives_a_stale_value() {
    let mut a = ready_app(); // off
    a.toggle(ToggleId::KeepAwake, Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Do(Op::ToggleKeepAwake { now_on: true })]);
    a.on_update(Update::KeepAwake(Ok(Some(false))), Instant::now()); // read before the toggle
    a.on_update(Update::Done(Op::ToggleKeepAwake { now_on: true }, Ok(())), Instant::now());
    assert_eq!(a.toasts[0].text, "Keep awake: on");
    // Even if the displayed state was stale, the message follows the intended state.
    a.data.keep_awake = Loadable::Ready(Some(false));
    a.on_update(Update::Done(Op::ToggleKeepAwake { now_on: true }, Ok(())), Instant::now());
    assert_eq!(a.toasts[1].text, "Keep awake: on");
}

#[test]
fn toggling_from_an_unknown_state() {
    let mut a = app();
    a.take_requests();
    a.toggle(ToggleId::Dnd, Instant::now());
    assert!(a.take_requests().is_empty());
    assert_eq!(a.toasts[0].text, "Do not disturb: unknown state");
    assert!(a.toasts[0].error);
}

#[test]
fn changing_tab() {
    let mut a = ready_app();
    a.focus = 3;
    a.search.text = "x".into();
    a.go_tab(Tab::Sound, Instant::now());
    assert_eq!((a.tab, a.focus), (Tab::Sound, 0));
    assert_eq!(a.search, Search::default());
    assert_eq!(a.take_requests(), vec![Request::Refresh(vec![Domain::Audio])]);
    a.go_tab(Tab::Power, Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Refresh(vec![Domain::Battery])]); // the daemon's battery reading, once
}

#[test]
fn items_per_tab() {
    let mut a = ready_app();
    assert_eq!(a.items().len(), 7);
    a.go_tab(Tab::Sound, Instant::now());
    assert_eq!(
        a.items(),
        vec![
            Item::Slider(SliderId::Node(64)),
            Item::Slider(SliderId::Node(116)),
            Item::Slider(SliderId::Node(113)),
            Item::Button(Command::Open(External::Mixer)),
        ]
    );
    a.go_tab(Tab::Power, Instant::now());
    assert_eq!(a.items(), PowerAction::ALL.iter().map(|p| Item::Button(Command::Power(*p))).collect::<Vec<_>>());
    a.go_tab(Tab::Network, Instant::now());
    assert_eq!(a.items(), vec![Item::Toggle(ToggleId::Wifi), Item::WifiMore, Item::Button(Command::Open(External::Connections))]);
    a.go_tab(Tab::Bluetooth, Instant::now());
    assert_eq!(
        a.items(),
        vec![
            Item::Toggle(ToggleId::Bluetooth),
            Item::BtDevice("AA:BB:CC:DD:EE:01".into()),
            Item::BtDevice("00:11:22:33:44:55".into()),
            Item::Button(Command::Open(External::Bluetooth))
        ]
    );
}

#[test]
fn search_filter() {
    let mut a = ready_app();
    a.go_tab(Tab::Sound, Instant::now());
    a.search.text = "casq".into();
    let (sinks, sources) = a.visible_nodes();
    assert_eq!(sinks.iter().map(|n| n.id).collect::<Vec<_>>(), vec![116]);
    assert!(sources.is_empty());
    assert_eq!(a.items().len(), 2);
    a.focus = 3;
    a.clamp_focus();
    assert_eq!(a.focus, 1);
}

#[test]
fn activating_an_output_makes_it_the_default() {
    let mut a = ready_app();
    a.go_tab(Tab::Sound, Instant::now());
    a.take_requests();
    a.activate(Instant::now());
    let st = a.data.audio.ready().unwrap();
    assert!(st.sinks[0].default && !st.sinks[1].default);
    assert!(st.sources[0].default, "inputs do not move");
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetDefault(64))]);
}

#[test]
fn profile_is_bounded() {
    let mut a = ready_app();
    a.focus = 6;
    a.adjust(1, Instant::now());
    assert_eq!(a.data.profiles.ready().unwrap().active, "power-saver");
    a.adjust(1, Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetProfile("power-saver".into()))]);
}

#[test]
fn power_with_or_without_confirmation() {
    let mut a = ready_app();
    a.run_command(Command::Power(PowerAction::Poweroff), Instant::now());
    assert_eq!(a.overlay, Overlay::Confirm(Confirm { action: Asked::Session(PowerAction::Poweroff), yes_focused: false }));
    assert!(a.take_requests().is_empty());
    a.close_confirm(false);
    assert_eq!(a.overlay, Overlay::None);
    assert!(a.take_requests().is_empty());
    a.run_command(Command::Power(PowerAction::Poweroff), Instant::now());
    a.close_confirm(true);
    assert_eq!(a.take_requests(), vec![Request::Do(Op::Power(PowerAction::Poweroff))]);
    a.run_command(Command::Power(PowerAction::Lock), Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Do(Op::Power(PowerAction::Lock))]);
}

#[test]
fn power_tab_lists_four_actions() {
    let mut a = ready_app();
    a.go_tab(Tab::Power, Instant::now());
    let labels: Vec<_> = a
        .items()
        .into_iter()
        .filter_map(|i| match i {
            Item::Button(Command::Power(p)) => Some(p.label()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, ["Lock", "Log out", "Reboot", "Power off"]);
}

#[test]
fn logout_runs_at_once() {
    let mut a = ready_app();
    a.run_command(Command::Power(PowerAction::Logout), Instant::now());
    assert_eq!(a.overlay, Overlay::None, "no dialog");
    assert_eq!(a.take_requests(), vec![Request::Do(Op::Power(PowerAction::Logout))]);
}

#[test]
fn connections_runs_nmtui_edit_by_default() {
    let mut a = ready_app();
    assert_eq!(a.external_argv(External::Connections).as_slice(), ["nmtui-edit"]);
    assert_eq!(External::Connections.label(), "Edit connections");
    assert_eq!(External::from_slug("connections"), Some(External::Connections));
    assert_eq!(External::Connections.tab(), Tab::Network);
    a.run_command(Command::Open(External::Connections), Instant::now());
    assert_eq!(a.take_external(), Some(External::Connections));
    // A command the user set is run as given.
    a.config.commands.connections = alpheus_common::exec::argv::Argv::fixed(&["my-editor", "--x"]);
    assert_eq!(a.external_argv(External::Connections).as_slice(), ["my-editor", "--x"]);
    let entries = palette_entries(&[], &[], &SessionCommands::default());
    assert!(entries.iter().any(|(l, c)| l == "Edit connections" && *c == Command::Open(External::Connections)), "the palette lists it");
}

#[test]
fn external_tool() {
    let mut a = ready_app();
    a.run_command(Command::Open(External::Mixer), Instant::now());
    assert_eq!(a.take_external(), Some(External::Mixer));
    assert_eq!(a.take_external(), None);
    assert_eq!(a.external_argv(External::Mixer).as_slice(), vec!["wiremix"]);
    a.external_done(External::Mixer, Err("wiremix not found".into()), Instant::now());
    assert_eq!(a.status.error.as_deref(), Some("Per-app mixer: wiremix not found"));
    assert!(a.toasts[0].error);
}

#[test]
fn successful_action() {
    let mut a = ready_app();
    a.on_update(Update::Done(Op::SetWifi(false), Ok(())), Instant::now());
    assert_eq!(a.toasts[0].text, "Wi-Fi: off");
    assert_eq!(a.status.last.as_deref(), Some("Wi-Fi: off"));
    assert_eq!(a.take_requests(), vec![Request::Refresh(Tab::Home.read_domains(&a.session))]);
    a.on_update(Update::Done(Op::SetDefault(116), Ok(())), Instant::now());
    assert_eq!(a.toasts[1].text, "Output: CasqueBT");
    a.on_update(Update::Done(Op::SetDefault(113), Ok(())), Instant::now());
    assert_eq!(a.toasts[2].text, "Input: Stereo Microphone");
}

#[test]
fn successful_slider_has_no_message_or_reread() {
    let mut a = ready_app();
    a.on_update(Update::Done(Op::SetVolume(NodeRef::DefaultSink, 50), Ok(())), Instant::now());
    assert!(a.toasts.is_empty());
    assert!(a.take_requests().is_empty());
}

#[test]
fn failed_action() {
    let mut a = ready_app();
    let e = BackendError::Failed { tool: "dnd-tool".into(), code: Some(1), stderr: "boom".into() };
    a.on_update(Update::Done(Op::SetDnd(true), Err(e)), Instant::now());
    assert_eq!(a.status.error.as_deref(), Some("Do not disturb: dnd-tool failed (code 1): boom"));
    assert!(a.toasts[0].error);
    assert_eq!(a.take_requests().len(), 1, "re-read to cancel the optimistic display");
}

#[test]
fn tick_refreshes_home_by_domain() {
    let mut a = ready_app();
    a.on_tick(later(1100));
    assert_eq!(a.take_requests(), vec![Request::Refresh(vec![Domain::Volume])], "only the volume is due at 1 s");
    a.on_tick(later(10_100));
    assert_eq!(a.take_requests(), vec![Request::Refresh(Tab::Home.read_domains(&a.session))], "all due at 10 s");
    a.on_tick(later(10_500));
    assert!(a.take_requests().is_empty());
}

#[test]
fn tick_does_not_reread_a_failed_domain() {
    let mut a = ready_app();
    a.data.dnd = Loadable::Failed("dnd-tool failed (code 1)".into());
    a.on_tick(later(10_100));
    let r = a.take_requests();
    assert_eq!(r.len(), 1);
    let Request::Refresh(ds) = &r[0] else { panic!("{r:?}") };
    assert!(!ds.contains(&Domain::Dnd));
    assert_eq!(ds.len(), 7);
}

#[test]
fn tick_refreshes_each_tab_at_its_own_period() {
    for (tab, secs, d) in [
        (Tab::Sound, 2, vec![Domain::Audio]),
        (Tab::Network, 5, vec![Domain::Network, Domain::Airplane, Domain::Vpn]),
        (Tab::Bluetooth, 3, vec![Domain::Bluetooth, Domain::Paired]),
        (Tab::Displays, 2, vec![Domain::Displays, Domain::NightAuto]),
    ] {
        let mut a = ready_app();
        let t0 = Instant::now();
        a.go_tab(tab, t0);
        a.take_requests();
        let at = |ms| t0 + Duration::from_millis(ms);
        a.on_tick(at(secs * 1000 - 900));
        assert!(a.take_requests().is_empty(), "{tab:?}: not read before {secs} s");
        a.on_tick(at(secs * 1000 + 100));
        assert_eq!(a.take_requests(), vec![Request::Refresh(d)], "{tab:?}: read at {secs} s");
        a.on_tick(at(secs * 1000 + 1000));
        assert!(a.take_requests().is_empty(), "{tab:?}: the period restarted from the read");
    }
}

/// Home's domains each keep their own period: over a simulated minute of one tick per second, the
/// ones that cost a process (profiles' interpreter, `nmcli`, `bluetoothctl`) are read a few times,
/// not sixty. The figures are the center's idle cost, pinned in `docs/measurements.md`.
#[test]
fn home_reads_each_domain_at_its_own_period() {
    let mut a = ready_app();
    let t0 = Instant::now();
    a.go_tab(Tab::Home, t0);
    a.take_requests();
    let mut count = HashMap::<Domain, u32>::new();
    for s in 1..=60u64 {
        a.on_tick(t0 + Duration::from_millis(s * 1000 + 50));
        for d in refreshed(&a.take_requests()) {
            *count.entry(d).or_default() += 1;
        }
    }
    let n = |d| count.get(&d).copied().unwrap_or(0);
    assert_eq!(n(Domain::Volume), 60);
    assert_eq!(n(Domain::Brightness), 30);
    assert_eq!(n(Domain::Dnd), 30);
    assert_eq!(n(Domain::Network), 12);
    assert_eq!(n(Domain::Bluetooth), 12);
    assert_eq!(n(Domain::KeepAwake), 12);
    assert_eq!(n(Domain::Profiles), 6);
    assert_eq!(n(Domain::KbdBacklight), 6);
}

/// An action reads its tab at once, not when the domain's period comes round; entering a tab too.
#[test]
fn an_action_and_entering_a_tab_read_at_once() {
    let mut a = ready_app();
    let t0 = Instant::now();
    a.go_tab(Tab::Home, t0);
    a.take_requests();
    a.on_update(Update::Done(Op::SetDnd(true), Ok(())), t0 + Duration::from_millis(100));
    assert!(refreshed(&a.take_requests()).contains(&Domain::Profiles), "the whole tab, 0.1 s after the last read");
    a.go_tab(Tab::Network, t0 + Duration::from_millis(200));
    assert!(refreshed(&a.take_requests()).contains(&Domain::Network));
}

/// Unfocused, every period is five times longer (the window may still be in view, tiled beside the
/// focused one: it slows down, it never freezes); the return reads nothing at once, and a key or a
/// mouse event proves the focus when the terminal reports none.
#[test]
fn an_unfocused_terminal_reads_at_five_times_the_period() {
    let mut a = ready_app();
    let t0 = Instant::now();
    a.go_tab(Tab::Home, t0);
    a.take_requests();
    a.on_focus(false);
    let mut count = HashMap::<Domain, u32>::new();
    for s in 1..=100u64 {
        a.on_tick(t0 + Duration::from_secs(s));
        for d in refreshed(&a.take_requests()) {
            *count.entry(d).or_default() += 1;
        }
    }
    let n = |d| count.get(&d).copied().unwrap_or(0);
    assert_eq!(n(Domain::Volume), 20, "1 s becomes 5 s");
    assert_eq!(n(Domain::Network), 4, "5 s becomes 25 s");
    assert_eq!(n(Domain::Profiles), 2, "10 s becomes 50 s");
    let t1 = t0 + Duration::from_secs(101);
    a.on_focus(true);
    assert!(a.take_requests().is_empty(), "the return reads nothing by itself");
    a.on_tick(t1 + Duration::from_millis(100));
    assert_eq!(refreshed(&a.take_requests()), vec![Domain::Volume], "the next tick reads what is due at the normal periods");
}

#[test]
fn a_key_or_a_mouse_event_proves_the_focus() {
    let mut a = ready_app();
    let now = Instant::now();
    a.on_focus(false);
    a.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE), now);
    assert!(a.focused);
    a.on_focus(false);
    let m = MouseEvent { kind: MouseEventKind::Moved, column: 0, row: 0, modifiers: KeyModifiers::NONE };
    a.on_mouse(m, &HitMap::default(), now);
    assert!(a.focused);
}

fn refreshed(r: &[Request]) -> Vec<Domain> {
    r.iter()
        .flat_map(|q| match q {
            Request::Refresh(ds) => ds.clone(),
            Request::Do(_) | Request::Diag(_) => Vec::new(),
        })
        .collect()
}

#[test]
fn failed_domain_reread_every_fifteen_seconds() {
    let mut a = ready_app();
    let t0 = Instant::now();
    a.go_tab(Tab::Home, t0); // full read at t0
    a.take_requests();
    a.data.dnd = Loadable::Failed("dnd-tool failed (code 1)".into());
    let at = |ms| t0 + Duration::from_millis(ms);
    a.on_tick(at(1100));
    assert!(!refreshed(&a.take_requests()).contains(&Domain::Dnd), "not read at 1 s");
    a.on_tick(at(14_900));
    assert!(!refreshed(&a.take_requests()).contains(&Domain::Dnd), "not read before 15 s");
    a.on_tick(at(15_100));
    let r = refreshed(&a.take_requests());
    assert_eq!(r, vec![Domain::Dnd], "read at 15 s, without waiting for the normal tick");
    a.on_tick(at(16_200));
    assert!(!refreshed(&a.take_requests()).contains(&Domain::Dnd), "the 15 s period restarts");
    a.on_tick(at(30_200));
    assert!(refreshed(&a.take_requests()).contains(&Domain::Dnd));
}

/// A node slider reads as loading while the audio data is not there, and when the data is there
/// but holds no such node; a failed read shows as failed.
#[test]
fn a_node_slider_is_loading_until_its_node_is_in_the_data() {
    let mut a = ready_app();
    assert_eq!(a.slider_loadable(SliderId::Node(116)), Loadable::Ready(62));
    assert_eq!(a.slider_loadable(SliderId::Node(999)), Loadable::Loading);
    a.data.audio = Loadable::Failed("wpctl not found".into());
    assert_eq!(a.slider_loadable(SliderId::Node(116)), Loadable::Failed("wpctl not found".into()));
    a.data.audio = Loadable::Loading;
    assert_eq!(a.slider_loadable(SliderId::Node(116)), Loadable::Loading);
}

/// The palette lists the energy profiles only once the machine has told which it has.
#[test]
fn the_palette_lists_energy_profiles_only_once_they_are_read() {
    let mut a = ready_app();
    let labels = |a: &App| a.palette_matches().into_iter().map(|(l, _)| l).collect::<Vec<_>>();
    assert!(labels(&a).contains(&"Profile: Balanced".to_string()));
    a.data.profiles = Loadable::Loading;
    assert!(labels(&a).iter().all(|l| !l.starts_with("Profile: ")), "{:?}", labels(&a));
}

/// A failed domain that has no recorded read yet is read at the next tick, without waiting for the
/// tab's period (the 15 seconds only space out reads that did happen).
#[test]
fn a_failed_domain_never_read_is_read_at_the_next_tick() {
    let mut a = ready_app();
    let t0 = Instant::now();
    a.go_tab(Tab::Home, t0);
    a.take_requests();
    a.data.dnd = Loadable::Failed("dnd-tool failed (code 1)".into());
    a.last_read.remove(&Domain::Dnd);
    a.on_tick(t0 + Duration::from_millis(100));
    assert_eq!(refreshed(&a.take_requests()), vec![Domain::Dnd]);
}

#[test]
fn failed_tab_reread_only_at_fifteen_seconds() {
    let mut a = ready_app();
    let t0 = Instant::now();
    a.go_tab(Tab::Sound, t0);
    a.take_requests();
    a.data.audio = Loadable::Failed("wpctl not found".into());
    a.on_tick(t0 + Duration::from_millis(2100));
    assert!(a.take_requests().is_empty(), "not read at the 2 s tick");
    a.on_tick(t0 + Duration::from_millis(15_100));
    assert_eq!(a.take_requests(), vec![Request::Refresh(vec![Domain::Audio])]);
}

#[test]
fn tick_reads_nothing_on_power() {
    let mut a = ready_app();
    let t0 = Instant::now();
    a.go_tab(Tab::Power, t0);
    a.take_requests();
    a.on_tick(t0 + Duration::from_secs(60));
    assert!(a.take_requests().is_empty());
}

#[test]
fn messages_expire_and_are_capped_at_three() {
    let mut a = ready_app();
    for _ in 0..5 {
        a.on_update(Update::Done(Op::SetWifi(true), Ok(())), Instant::now());
    }
    assert_eq!(a.toasts.len(), 3);
    a.on_tick(Instant::now() + TOAST_TTL + Duration::from_millis(100));
    assert!(a.toasts.is_empty());
}

#[test]
fn palette_without_accents() {
    let mut a = ready_app();
    a.overlay = Overlay::Palette(Palette { query: "poweroff".into(), selected: 0 });
    assert_eq!(a.palette_matches()[0].0, "Power off");
    a.palette_run(None, Instant::now());
    assert!(matches!(a.overlay, Overlay::Confirm(_)));
}

#[test]
fn startup_warning() {
    let mut a = app();
    a.warn("invalid config.toml: x".into());
    assert_eq!(a.status.warning.as_deref(), Some("invalid config.toml: x"));
    assert_eq!(a.status.error, None);
    a.warn("invalid colors.toml: y".into());
    assert_eq!(a.status.warning.as_deref(), Some("invalid config.toml: x ; invalid colors.toml: y"), "neither is lost");
}

#[test]
fn the_warning_survives_actions() {
    let mut a = ready_app();
    a.warn("invalid config.toml: x".into());
    let e = BackendError::Failed { tool: "dnd-tool".into(), code: Some(1), stderr: "boom".into() };
    a.on_update(Update::Done(Op::SetDnd(true), Err(e)), Instant::now());
    assert!(a.status.error.is_some());
    a.on_update(Update::Done(Op::SetWifi(false), Ok(())), Instant::now());
    assert_eq!(a.status.error, None, "the last action error is cleared on the next success");
    assert_eq!(a.status.warning.as_deref(), Some("invalid config.toml: x"), "the warning remains");
}

#[test]
fn an_empty_session_command_hides_its_power_action() {
    use alpheus_common::backends::power::session_commands::SessionCommands;
    // The neutral defaults: no log out.
    let mut a = app();
    a.go_tab(Tab::Power, Instant::now());
    let shown = |a: &App| -> Vec<PowerAction> {
        a.items()
            .into_iter()
            .map(|i| match i {
                Item::Button(Command::Power(p)) => p,
                other => panic!("{other:?}"),
            })
            .collect()
    };
    assert_eq!(shown(&a), vec![PowerAction::Lock, PowerAction::Reboot, PowerAction::Poweroff]);
    let labels = |a: &App| a.palette_matches().into_iter().map(|(l, _)| l).collect::<Vec<_>>();
    assert!(!labels(&a).contains(&"Log out".to_string()), "not in the palette either");
    // Everything empty: no button at all.
    a.session = SessionCommands { lock: None, logout: None, reboot: None, poweroff: None, ..SessionCommands::default() };
    assert_eq!(shown(&a), vec![]);
    assert!(!labels(&a).contains(&"Power off".to_string()));
    // The focus never points past the shorter list.
    a.focus = 3;
    a.clamp_focus();
    assert_eq!(a.focus, 0);
}

#[test]
fn home_items_follow_keep_awake() {
    let mut a = ready_app();
    assert_eq!(a.items().len(), 7);
    assert!(a.items().contains(&Item::Toggle(ToggleId::KeepAwake)));
    a.session.keep_awake = None;
    assert_eq!(
        a.items(),
        vec![
            Item::Slider(SliderId::Volume),
            Item::Slider(SliderId::Brightness),
            Item::Toggle(ToggleId::Wifi),
            Item::Toggle(ToggleId::Bluetooth),
            Item::Toggle(ToggleId::Dnd),
            Item::Profile,
        ]
    );
}

#[test]
fn an_unconfigured_keep_awake_is_never_read() {
    let mut a =
        App::with_session(Config::default(), Theme::default(), Keymap::default(), SessionCommands::default(), Tab::Home, Instant::now());
    let reads = |a: &mut App| {
        a.take_requests()
            .into_iter()
            .flat_map(|r| match r {
                Request::Refresh(ds) => ds,
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>()
    };
    let first = reads(&mut a);
    assert_eq!(first.len(), 7, "the first load: {first:?}");
    assert!(!first.contains(&Domain::KeepAwake));
    a.on_tick(later(10_100));
    let tick = reads(&mut a);
    assert_eq!(tick.len(), 7, "a later tick: {tick:?}");
    assert!(!tick.contains(&Domain::KeepAwake));
    // Leaving the tab and coming back reads the tab's domains again, still without it.
    a.go_tab(Tab::Sound, later(1200));
    a.take_requests();
    a.go_tab(Tab::Home, later(1300));
    assert!(!reads(&mut a).contains(&Domain::KeepAwake));
    // Configured, it is read.
    a.session.keep_awake = Some(home::test_keep_awake());
    a.on_tick(later(2500));
    assert!(reads(&mut a).contains(&Domain::KeepAwake));
}
