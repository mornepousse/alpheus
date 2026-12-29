use super::pass::{MAX_IDLE_SPINS, dispatch_timeout, end_of_session, keeps_running};
use super::read::{describe, theme};
use super::*;
use crate::startup::feed::{DeferredRedraw, after_dispatch, dispatch_msg, messages};
use crate::startup::wanted::{camera_wanted, keyboard_wanted, keyboard_wanted_for, sound_scope, wanted, wanted_for};
use crate::startup::windows_feed::{WindowsFeed, after_dispatch_windows, note_compositor_message};
use alpheus_bar::state::bar::Bar;
use alpheus_common::backends::sound::volume::Volume;
use alpheus_common::exec::argv::{Argv, Override};
use alpheus_common::theme::mode::Mode as Scheme;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_compositor::state::example::example;
use alpheus_config::bar::needs::Needs;
use alpheus_config::{
    bar::module_id::ModuleId, modules::resources::ResourcesConfig, notify::osd_config::OsdConfig, notify::osd_kind::OsdKind,
};
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::resources::sample::Sample;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_sources_dbus::session::system_state::SystemState;
use alpheus_sources_dbus::wire::domain::Domain;
use alpheus_vocab::power::power_state::PowerState;

const BEFORE: LocalTime = LocalTime { year: 2026, month: 10, day: 4, weekday: 0, hour: 14, minute: 5, second: 9 };
const AFTER: LocalTime = LocalTime { minute: 47, ..BEFORE };

/// The camera watch (an inotify instance, a scan) exists only with `privacy`.
#[test]
fn the_camera_watch_starts_only_with_privacy() {
    assert!(camera_wanted(&[ModuleId::Privacy]));
    assert!(camera_wanted(&[ModuleId::Clock, ModuleId::Privacy]));
    assert!(!camera_wanted(&[ModuleId::Clock, ModuleId::Volume]));
    assert!(!camera_wanted(&[]));
    let without: Vec<ModuleId> = ModuleId::ALL.into_iter().filter(|m| *m != ModuleId::Privacy).collect();
    assert!(!camera_wanted(&without));
}

/// The compositor source reads the keyboard only when a module asks.
#[test]
fn keyboard_wanted_follows_needs() {
    assert!(keyboard_wanted_for(Needs::KEYBOARD));
    assert!(keyboard_wanted_for(Needs::KEYBOARD.or(Needs::SOUND)));
    assert!(!keyboard_wanted_for(Needs::NONE));
    assert!(!keyboard_wanted_for(Needs::SOUND.or(Needs::OSD_SCOPE).or(Needs::UNITS)));
    assert!(!keyboard_wanted(&[], &OsdConfig::default()));
}

/// The `keyboard` module is what asks: with it the layout is read, without it (the default bar
/// included) it is not.
#[test]
fn keyboard_wanted_with_the_module() {
    assert!(keyboard_wanted(&[ModuleId::Keyboard], &OsdConfig::default()));
    assert!(keyboard_wanted(&[ModuleId::Workspaces, ModuleId::Keyboard, ModuleId::Clock], &OsdConfig::default()));
    assert!(!keyboard_wanted(&ModuleId::defaults(), &OsdConfig::default()), "the default bar does not read it");
    assert!(keyboard_wanted(&ModuleId::ALL, &OsdConfig::default()));
}

/// An OSD with the `layout` kind reads the layout too, without the bar module.
#[test]
fn keyboard_wanted_by_the_layout_kind_alone() {
    let layout = OsdConfig { kinds: vec![OsdKind::Layout], ..OsdConfig::default() };
    assert!(keyboard_wanted(&[ModuleId::Osd], &layout));
    assert!(keyboard_wanted(&[ModuleId::Clock, ModuleId::Osd], &layout));
    let other = OsdConfig { kinds: vec![OsdKind::Volume, OsdKind::Track], ..OsdConfig::default() };
    assert!(!keyboard_wanted(&[ModuleId::Osd], &other), "another kind does not read it");
}

#[test]
fn layout_kind_without_osd_wants_nothing() {
    let layout = OsdConfig { kinds: vec![OsdKind::Layout], ..OsdConfig::default() };
    assert!(!keyboard_wanted(&[], &layout));
    assert!(!keyboard_wanted(&[ModuleId::Clock, ModuleId::Workspaces], &layout), "a kind without the osd module");
}

#[test]
fn privacy_alone_starts_the_sound_source() {
    assert!(wanted(&[ModuleId::Privacy], &OsdConfig::default()).sound);
    assert_eq!(
        wanted(&[ModuleId::Privacy], &OsdConfig::default()),
        Wanted { sound: true, dbus: vec![], resources: false, tray: false, media: false, notifications: false, failed: false },
        "the capture graph needs pw-dump and nothing else"
    );
    let without: Vec<ModuleId> = ModuleId::ALL
        .into_iter()
        .filter(|m| !matches!(m, ModuleId::Privacy | ModuleId::Volume | ModuleId::Osd | ModuleId::Quick))
        .collect();
    assert!(!wanted(&without, &OsdConfig::default()).sound, "every other module: no pw-dump");
}

#[test]
fn only_the_sources_the_modules_need() {
    let all = vec![Domain::Network, Domain::Bluetooth, Domain::Battery, Domain::Power, Domain::Units];
    assert_eq!(
        wanted(&ModuleId::ALL, &OsdConfig::default()),
        Wanted { sound: true, dbus: all, resources: true, tray: true, media: true, notifications: true, failed: true }
    );
    assert_eq!(
        wanted(&[ModuleId::Workspaces, ModuleId::Window, ModuleId::Clock], &OsdConfig::default()),
        Wanted { sound: false, dbus: vec![], resources: false, tray: false, media: false, notifications: false, failed: false }
    );
    assert_eq!(
        wanted(&[ModuleId::Battery], &OsdConfig::default()),
        Wanted {
            sound: false,
            dbus: vec![Domain::Battery],
            resources: false,
            tray: false,
            media: false,
            notifications: false,
            failed: false
        }
    );
    assert_eq!(
        wanted(&[ModuleId::Bluetooth, ModuleId::Clock], &OsdConfig::default()),
        Wanted {
            sound: false,
            dbus: vec![Domain::Bluetooth],
            resources: false,
            tray: false,
            media: false,
            notifications: false,
            failed: false
        }
    );
    assert_eq!(
        wanted(&[ModuleId::Battery, ModuleId::Network], &OsdConfig::default()),
        Wanted {
            sound: false,
            dbus: vec![Domain::Network, Domain::Battery],
            resources: false,
            tray: false,
            media: false,
            notifications: false,
            failed: false
        },
        "reading order, whatever the bar's order"
    );
    assert_eq!(
        wanted(&[ModuleId::Volume, ModuleId::Resources], &OsdConfig::default()),
        Wanted { sound: true, dbus: vec![], resources: true, tray: false, media: false, notifications: false, failed: false }
    );
    assert_eq!(
        wanted(&[ModuleId::Quick], &OsdConfig::default()).dbus,
        vec![Domain::Network, Domain::Bluetooth, Domain::Power],
        "the panel's Wi-Fi row (NetworkManager's state), the Bluetooth row (the bar's BtState) and power profile: read only, on the system bus"
    );
    assert_eq!(
        wanted(&[ModuleId::Quick, ModuleId::Network], &OsdConfig::default()).dbus,
        vec![Domain::Network, Domain::Bluetooth, Domain::Power],
        "the network domain read once for the module and the panel"
    );
}

/// The failed-units count is the `Units` domain, last in reading order. Only
/// the `failed` module asks for it (both managers' counts).
#[test]
fn the_units_domain_follows_its_need_and_only_the_failed_module_has_it() {
    use alpheus_config::bar::needs::Needs;
    assert_eq!(wanted_for(Needs::UNITS).dbus, vec![Domain::Units]);
    assert_eq!(
        wanted_for(Needs::UNITS.or(Needs::NETWORK).or(Needs::POWER_PROFILE)).dbus,
        vec![Domain::Network, Domain::Power, Domain::Units]
    );
    let without: Vec<ModuleId> = ModuleId::ALL.into_iter().filter(|m| *m != ModuleId::Failed).collect();
    assert!(!wanted(&without, &OsdConfig::default()).dbus.contains(&Domain::Units), "no other module sets it");
    assert!(!wanted(&without, &OsdConfig::default()).failed, "nor the user manager's count on the session bus");
    assert!(
        wanted(&[ModuleId::Failed], &OsdConfig::default()).dbus.contains(&Domain::Units)
            && wanted(&[ModuleId::Failed], &OsdConfig::default()).failed
    );
    assert!(wanted_for(Needs::UNITS).failed, "the same need asks for both counts");
    assert!(!wanted_for(Needs::NETWORK).failed);
    assert_eq!(wanted_for(Needs::NONE), wanted(&[], &OsdConfig::default()));
}

/// The power button reads nothing: no source, no thread.
#[test]
fn the_power_module_wants_no_source() {
    assert_eq!(
        wanted(&[ModuleId::Power], &OsdConfig::default()),
        Wanted { sound: false, dbus: vec![], resources: false, tray: false, media: false, notifications: false, failed: false }
    );
}

#[test]
fn wanted_tray_only_with_the_module() {
    assert!(wanted(&[ModuleId::Tray], &OsdConfig::default()).tray);
    assert!(wanted(&[ModuleId::Workspaces, ModuleId::Tray, ModuleId::Clock], &OsdConfig::default()).tray);
    let without: Vec<ModuleId> = ModuleId::ALL.into_iter().filter(|m| *m != ModuleId::Tray).collect();
    assert!(!wanted(&without, &OsdConfig::default()).tray, "every other module: no session bus");
    assert_eq!(
        wanted(&[ModuleId::Tray], &OsdConfig::default()),
        Wanted { sound: false, dbus: vec![], resources: false, tray: true, media: false, notifications: false, failed: false },
        "the tray alone"
    );
}

#[test]
fn wanted_media_only_with_the_module() {
    assert!(wanted(&[ModuleId::Media], &OsdConfig::default()).media);
    let without: Vec<ModuleId> = ModuleId::ALL.into_iter().filter(|m| *m != ModuleId::Media).collect();
    assert!(!wanted(&without, &OsdConfig::default()).media, "every other module: no MPRIS");
    assert_eq!(
        wanted(&[ModuleId::Media], &OsdConfig::default()),
        Wanted { sound: false, dbus: vec![], resources: false, tray: false, media: true, notifications: false, failed: false },
        "media alone needs no other source"
    );
}

#[test]
fn wanted_notifications_only_with_the_module() {
    assert!(wanted(&[ModuleId::Notifications], &OsdConfig::default()).notifications);
    let without: Vec<ModuleId> = ModuleId::ALL.into_iter().filter(|m| *m != ModuleId::Notifications).collect();
    assert!(!wanted(&without, &OsdConfig::default()).notifications, "every other module: no RequestName");
    assert_eq!(
        wanted(&[ModuleId::Notifications], &OsdConfig::default()),
        Wanted { sound: false, dbus: vec![], resources: false, tray: false, media: false, notifications: true, failed: false },
        "the bell alone needs no other source"
    );
}

#[test]
fn the_resources_period_comes_from_bar_toml() {
    assert_eq!(resources_period(&ResourcesConfig::default()), Duration::from_secs(2));
    assert_eq!(resources_period(&ResourcesConfig { interval: 5, ..ResourcesConfig::default() }), Duration::from_secs(5));
}

#[test]
fn system_messages_redraw_once_and_only_resources_resets_the_clock() {
    let mut c = Counter { bar: Bar::new(BarConfig::default()), dirty: false, redraws: 0, osd_flushes: 0 };
    let s = SystemState {
        network: Some(NetState::Offline),
        bluetooth: Some(BtState::Off),
        battery: Some(PowerState::default()),
        power: None,
        ..SystemState::default()
    };
    for m in messages(Some(s)) {
        on_message(&mut c, m, || AFTER);
    }
    on_message(&mut c, Msg::Sound(Some(SoundState::default())), || AFTER);
    assert_eq!(c.bar.clock, None, "network, bluetooth, battery, sound: not a clock-refreshing event");
    on_message(&mut c, Msg::Resources(Sample { cpu: Some(5), memory: Some(61), temperature: None, ..Sample::default() }), || AFTER);
    after_dispatch(&mut c);
    assert_eq!(c.redraws, 1, "a burst of system messages: one redraw");
    assert_eq!(c.bar.clock, Some(AFTER), "a resources tick also puts the clock right");
}

#[test]
fn a_compositor_event_or_a_resources_tick_resets_the_clock() {
    let mut b = Bar::new(BarConfig::default());
    assert!(dispatch_msg(&mut b, Msg::Clock(BEFORE), || AFTER));
    assert_eq!(b.clock, Some(BEFORE), "a clock tick does not reread the time");
    assert!(dispatch_msg(&mut b, Msg::Compositor(Some(example())), || AFTER));
    assert_eq!(b.clock, Some(AFTER), "coming out of sleep: the clock follows the first event");
    assert!(!dispatch_msg(&mut b, Msg::Compositor(Some(example())), || AFTER), "nothing new: no redraw");
    // Resources has no down state, so a sleeping laptop with nothing
    // compositor-related happening right after resume (no focus
    // change yet) still gets the clock corrected by the next reading.
    assert!(dispatch_msg(&mut b, Msg::Clock(BEFORE), || AFTER), "clock put back stale for this part of the test");
    assert_eq!(b.clock, Some(BEFORE));
    let sample = Sample { cpu: Some(10), memory: Some(50), temperature: Some(40), ..Sample::default() };
    assert!(dispatch_msg(&mut b, Msg::Resources(sample), || AFTER));
    assert_eq!(b.clock, Some(AFTER), "a resources tick follows the clock too, with no compositor event needed");
}

/// Replaces `App` (wayland/app/mod.rs, a real Wayland connection): counts
/// redraws instead of actually drawing.
struct Counter {
    bar: Bar,
    dirty: bool,
    redraws: u32,
    osd_flushes: u32,
}

impl DeferredRedraw for Counter {
    fn bar_mut(&mut self) -> &mut Bar {
        &mut self.bar
    }
    fn dirty_mut(&mut self) -> &mut bool {
        &mut self.dirty
    }
    fn redraw_now(&mut self) {
        self.redraws += 1;
    }
    fn flush_osd(&mut self) {
        self.osd_flushes += 1;
    }
}

/// A burst of sound messages updates the OSD's model each time but draws
/// its pill once, after the pass, whether the bar redraws or not (a microphone flip alone does
/// not redraw the bar).
#[test]
fn the_osd_is_drawn_once_per_pass_with_or_without_a_bar_redraw() {
    let mut c = Counter { bar: Bar::new(BarConfig::default()), dirty: false, redraws: 0, osd_flushes: 0 };
    after_dispatch(&mut c);
    assert_eq!((c.redraws, c.osd_flushes), (0, 1), "no bar redraw, the pill's draw still flushed");
    for p in [40, 41, 42] {
        on_message(
            &mut c,
            Msg::Sound(Some(SoundState { sink: Some(Volume { percent: p, muted: false }), ..SoundState::default() })),
            || AFTER,
        );
    }
    after_dispatch(&mut c);
    assert_eq!((c.redraws, c.osd_flushes), (1, 2), "one of each per pass");
}

#[test]
fn a_burst_of_messages_redraws_only_once() {
    let mut c = Counter { bar: Bar::new(BarConfig::default()), dirty: false, redraws: 0, osd_flushes: 0 };
    // A burst of 9 messages that EACH change the display (toggling
    // Some/None, like the up to 9 grids from a single niri burst over 3
    // screens): each one calls `on_message`, none draws directly —
    // otherwise this test would not bite (a repeated message, itself,
    // changes nothing from the second one on: see
    // `state::tests::messages_and_changes`).
    for i in 0..9 {
        let e = if i % 2 == 0 { Some(example()) } else { None };
        on_message(&mut c, Msg::Compositor(e), || BEFORE);
    }
    after_dispatch(&mut c);
    assert_eq!(c.redraws, 1, "burst of 9 messages that all change the display: one redraw, not 9");
    assert!(!c.dirty, "the flag drops back down after the redraw");
    // Nothing new in the next burst: no redraw at all.
    on_message(&mut c, Msg::Compositor(Some(example())), || BEFORE);
    after_dispatch(&mut c);
    assert_eq!(c.redraws, 1, "nothing changed: no further redraw");
}

#[test]
fn exit_code_dispatch_failure_returns_1() {
    assert_eq!(exit_code(false), 0, "requested stop: code 0, a supervisor must not relaunch");
    assert_eq!(exit_code(true), 1, "the event loop's dispatch failed: code != 0, a supervisor must relaunch");
}

#[test]
fn end_of_session_recognizes_epipe_and_econnreset_only() {
    assert!(end_of_session(&io::Error::from(io::ErrorKind::BrokenPipe)), "EPIPE: compositor gone, socket closed");
    assert!(end_of_session(&io::Error::from(io::ErrorKind::ConnectionReset)), "ECONNRESET: same thing on read");
    assert!(!end_of_session(&io::Error::from(io::ErrorKind::PermissionDenied)), "a real error stays a failure");
    assert!(!end_of_session(&io::Error::other("protocol error")), "same here");
}

#[test]
fn end_of_session_traverses_calloop_nesting() {
    use smithay_client_toolkit::reexports::calloop::Error as LoopError;
    // Observed with a headless sway whose compositor was killed:
    // calloop sometimes returns an `OtherError` wrapping a source's
    // `IoError`, instead of returning it directly — the real system
    // error is then at the second level of `source()`, not the first.
    let direct = LoopError::IoError(io::Error::from(io::ErrorKind::BrokenPipe));
    assert!(end_of_session(&direct), "direct case: IoError at the first level");
    let nested = LoopError::OtherError(Box::new(LoopError::IoError(io::Error::from(io::ErrorKind::BrokenPipe))));
    assert!(end_of_session(&nested), "observed case: OtherError(IoError(EPIPE))");
    let unrelated = LoopError::OtherError(Box::new(io::Error::other("protocol error")));
    assert!(!end_of_session(&unrelated), "nested but not EPIPE/ECONNRESET: still a failure");
}

/// A removed bar.toml key (`[tray] tooltips`, retired in 0.4.5) is logged once at the start as an
/// unknown key (its name, never its value), and the whole file falls back to the defaults.
#[test]
fn the_start_logs_a_refused_bar_key_once() {
    let d = std::env::temp_dir().join(format!("alpheus-settings-retired-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("bar.toml"), "[tray]\ntooltips = false\n").unwrap();
    let (c, w, _, _) = settings(&d);
    assert_eq!(c, BarConfig::default(), "the whole file fell back to the defaults");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].starts_with("bar.toml invalid") && w[0].contains("tooltips") && !w[0].contains("false"), "{w:?}");
    let _ = std::fs::remove_dir_all(&d);
}

/// An invalid launcher.toml is logged at the start (one line naming the key, never its value), as
/// well as when the launcher opens: 0.4.3 logged a retired `[wallpaper] set` here.
#[test]
fn the_start_logs_an_invalid_launcher_toml_once() {
    let d = std::env::temp_dir().join(format!("alpheus-settings-launcher-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("launcher.toml"), "[wallpaper]\ndir = \"/srv/walls\"\nset = [\"paint-secret\"]\n").unwrap();
    let (_, w, wallpaper, _) = settings(&d);
    assert!(!wallpaper.enabled(), "the whole file fell back to the defaults");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].starts_with("launcher.toml invalid") && w[0].contains("set") && !w[0].contains("secret"), "{w:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn settings_absent_or_invalid() {
    let d = std::env::temp_dir().join(format!("alpheus-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let expected = BarConfig::default();
    let (c, w, _, _) = settings(&d);
    assert_eq!((c, w.len()), (expected.clone(), 0));
    std::fs::write(d.join("bar.toml"), "modules = [\"weather\"]").unwrap();
    let (c, w, _, _) = settings(&d);
    assert_eq!(c, expected, "defaults, More… left to the managed window");
    assert!(w.iter().any(|m| m.contains("bar.toml")), "{w:?}");
    // The launcher's terminal does not shape More…: unset stays None, given is kept.
    std::fs::write(d.join("bar.toml"), "height = 22\n").unwrap();
    std::fs::write(d.join("launcher.toml"), "terminal = [\"alacritty\", \"-e\"]\n").unwrap();
    assert_eq!(settings(&d).0.quick.wifi_more, Override::Default);
    std::fs::write(d.join("bar.toml"), "[quick]\nwifi_more = []\n").unwrap();
    assert_eq!(settings(&d).0.quick.wifi_more, Override::Off, "given in bar.toml: kept");
    std::fs::write(d.join("bar.toml"), "[quick]\nmixer = []\n").unwrap();
    assert_eq!(settings(&d).0.quick.mixer, Override::Off, "given in bar.toml: kept");
    let _ = std::fs::remove_dir_all(&d);
}

/// The startup theme goes through the shared resolver (load_settings,
/// effective_mode, resolve) and is described in one line.
#[test]
fn the_theme_is_read_resolved_and_described() {
    use alpheus_common::theme::presets::preset;
    use alpheus_common::theme::settings::source::ThemeSource;
    let d = std::env::temp_dir().join(format!("alpheus-theme-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (s, r, w) = theme(&d, &ThemeSaved::default(), None);
    assert_eq!((r, w.len()), (Roles::default(), 0), "nothing written: catppuccin, dark (no portal)");
    assert_eq!(describe(&s, Scheme::Dark), "catppuccin, dark (auto)");
    std::fs::write(d.join("colors.toml"), "bg = 3").unwrap();
    let (s, r, w) = theme(&d, &ThemeSaved::default(), None);
    assert_eq!(s.source, ThemeSource::Wallpaper, "colors.toml without theme.toml: the wallpaper, as before themes");
    assert_eq!(r, Roles::default(), "an invalid one: catppuccin");
    assert!(w.iter().any(|m| m.contains("colors.toml")), "{w:?}");
    std::fs::write(d.join("theme.toml"), "theme = \"gruvbox\"\nmode = \"auto\"\n").unwrap();
    let (s, r, _) = theme(&d, &ThemeSaved::default(), Some(Scheme::Light));
    assert_eq!(r, preset("gruvbox").unwrap().light.unwrap(), "auto follows the portal's word");
    assert_eq!(describe(&s, Scheme::Light), "gruvbox, light (auto)");
    std::fs::write(d.join("theme.toml"), "theme = \"wallpaper\"\nmode = \"dark\"\n").unwrap();
    assert_eq!(describe(&theme(&d, &ThemeSaved::default(), Some(Scheme::Light)).0, Scheme::Dark), "wallpaper, dark");
    let _ = std::fs::remove_dir_all(&d);
}

/// Mirrors `a_burst_of_messages_redraws_only_once`, for the launcher's
/// windows: a burst of several `Msg::Compositor` messages in the same
/// `dispatch()` pass must feed the launcher once, never once per
/// message; a pass with none at all must not feed it again on a stale
/// flag.
struct WindowsCounter {
    dirty: bool,
    feeds: u32,
}

impl WindowsFeed for WindowsCounter {
    fn windows_dirty_mut(&mut self) -> &mut bool {
        &mut self.dirty
    }
    fn feed_windows_now(&mut self) {
        self.feeds += 1;
    }
}

#[test]
fn a_burst_of_compositor_messages_feeds_the_launcher_once() {
    let mut c = WindowsCounter { dirty: false, feeds: 0 };
    for i in 0..9 {
        let m = if i % 2 == 0 { Msg::Compositor(Some(example())) } else { Msg::Clock(BEFORE) };
        note_compositor_message(&mut c, &m);
    }
    after_dispatch_windows(&mut c);
    assert_eq!(c.feeds, 1, "a burst of several compositor messages: one re-rank, not N");
    assert!(!c.dirty, "the flag drops back down after the feed");
    // No compositor message in this pass: the stale flag from the
    // previous pass must not still be set, and nothing is fed again.
    note_compositor_message(&mut c, &Msg::Clock(BEFORE));
    after_dispatch_windows(&mut c);
    assert_eq!(c.feeds, 1, "nothing compositor-related this pass: no re-rank");
}

#[test]
fn the_sound_source_publishes_for_the_osd_only_with_its_module() {
    assert_eq!(sound_scope(&[ModuleId::Volume, ModuleId::Osd], &OsdConfig::default()), Scope::Osd);
    assert_eq!(sound_scope(&[ModuleId::Osd], &OsdConfig::default()), Scope::Osd);
    assert_eq!(sound_scope(&[ModuleId::Volume, ModuleId::Clock], &OsdConfig::default()), Scope::Bar, "bar-only: the sink's volume alone");
}

#[test]
fn the_osd_alone_starts_the_sound_source() {
    assert!(wanted(&[ModuleId::Osd], &OsdConfig::default()).sound, "the OSD reads pw-dump even without the volume module");
    assert!(wanted(&[ModuleId::Volume], &OsdConfig::default()).sound);
    assert!(!wanted(&[ModuleId::Workspaces, ModuleId::Clock], &OsdConfig::default()).sound);
}

/// The panel's volume and microphone rows read pw-dump, even without the volume
/// module; the sink list is the panel's to ask for while it is open, never the base scope.
#[test]
fn the_quick_panel_reads_the_sound() {
    assert!(wanted(&[ModuleId::Quick], &OsdConfig::default()).sound);
    assert_eq!(sound_scope(&[ModuleId::Quick], &OsdConfig::default()), Scope::Bar);
    assert!(!wanted(&[ModuleId::Clock], &OsdConfig::default()).sound, "nothing else asks for it");
}

fn shield_in(flag: &str) -> alpheus_config::commands::shield_config::ShieldConfig {
    alpheus_config::commands::shield_config::ShieldConfig {
        flag: flag.into(),
        on: Some(Argv::fixed(&["x", "on"])),
        off: Some(Argv::fixed(&["x", "off"])),
        ..Default::default()
    }
}

#[test]
fn a_partial_shield_table_warns_and_turns_off() {
    let cfg = Path::new("/home/test/.config/alpheus");
    let mut s = alpheus_config::commands::shield_config::ShieldConfig { flag: "/var/lib/test-shield/on".into(), ..Default::default() };
    let w = resolve_shield(&mut s, cfg).expect("a warning");
    assert!(w.contains("needs flag, on and off"), "{w}");
    assert!(!s.configured() && s == alpheus_config::commands::shield_config::ShieldConfig::default());
    // Only an allow: partial too.
    let mut s = alpheus_config::commands::shield_config::ShieldConfig { allow: Some(Argv::fixed(&["x", "{id}"])), ..Default::default() };
    assert!(resolve_shield(&mut s, cfg).is_some());
    // Nothing at all: silent.
    let mut s = alpheus_config::commands::shield_config::ShieldConfig::default();
    assert_eq!(resolve_shield(&mut s, cfg), None);
    // A complete one elsewhere: kept, silent.
    let mut s = shield_in("/var/lib/test-shield/on");
    assert_eq!(resolve_shield(&mut s, cfg), None);
    assert!(s.configured());
}

#[test]
fn a_flag_sharing_the_config_directory_is_refused() {
    let cfg = Path::new("/home/test/.config/alpheus");
    for flag in [
        "/home/test/.config/alpheus/on",     // in the config directory
        "/home/test/.config/on",             // in its parent
        "/home/test/.config/alpheus/sub/on", // a missing directory waiting in the config directory
        "/home/test/.config/other/on",       // siblings, both possibly missing
    ] {
        let mut s = shield_in(flag);
        let w = resolve_shield(&mut s, cfg).unwrap_or_else(|| panic!("{flag} accepted"));
        assert!(w.contains("must not share a directory"), "{w}");
        assert!(!s.configured(), "{flag}");
    }
    for flag in ["/var/lib/test-shield/on", "/home/test/on", "/home/test/state/on", "/home/test/.config/other/deeper/on"] {
        let mut s = shield_in(flag);
        assert_eq!(resolve_shield(&mut s, cfg), None, "{flag}");
        assert!(s.configured());
    }
}

#[test]
fn the_flag_location_is_compared_after_lexical_normalisation() {
    let cfg = Path::new("/home/test/.config/alpheus");
    for flag in [
        "/home/test/.config/alpheus/../alpheus/on",
        "/home/test/x/../.config/alpheus/on",
        "/home/test/./.config/alpheus/./on",
        "/home/test/.config/alpheus/sub/../../on",
    ] {
        let mut s = shield_in(flag);
        assert!(resolve_shield(&mut s, cfg).is_some(), "{flag} accepted");
        assert!(!s.configured(), "{flag}");
    }
    let mut s = shield_in("/var/lib/a/../test-shield/on");
    assert_eq!(resolve_shield(&mut s, cfg), None);
    assert!(s.configured());
}

#[test]
fn settings_carries_the_shield_warning() {
    let d = std::env::temp_dir().join(format!("alpheus-shield-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("bar.toml"), "[shield]\nflag = \"/var/lib/test-shield/on\"\n").unwrap();
    let (c, w, _, _) = settings(&d);
    assert!(!c.shield.configured());
    assert!(w.iter().any(|m| m.starts_with("shield:")), "{w:?}");
    let _ = std::fs::remove_dir_all(&d);
}

/// The guard leaves the loop its usual second after a signal, and the recorder's two seconds more
/// while alpheus records: the shutdown waits for the recorder to finish its file, and the forced
/// exit never cuts that wait short.
#[test]
fn the_shutdown_grace_covers_the_recorders_stop_while_recording() {
    assert_eq!(shutdown_grace(false), GRACE);
    assert_eq!(shutdown_grace(true), GRACE + alpheus_captures::output::record::STOP_LIMIT);
    assert!(shutdown_grace(true) > alpheus_captures::output::record::STOP_LIMIT, "the wait ends before the forced exit");
}

/// `[osd]` with these `kinds`, the rest by default.
fn osd_kinds(kinds: &[OsdKind]) -> OsdConfig {
    OsdConfig { kinds: kinds.to_vec(), ..OsdConfig::default() }
}

#[test]
fn osd_without_sound_kinds_needs_no_sound() {
    let w = wanted(&[ModuleId::Osd], &osd_kinds(&[OsdKind::Bluetooth]));
    assert!(!w.sound, "no volume nor mic kind: no pw-dump for the OSD");
    assert_eq!(w.dbus, [Domain::Bluetooth]);
    assert_eq!(sound_scope(&[ModuleId::Osd, ModuleId::Volume], &osd_kinds(&[OsdKind::Bluetooth])), Scope::Bar);
    assert!(wanted(&[ModuleId::Osd], &osd_kinds(&[OsdKind::Mic])).sound, "the microphone pill reads pw-dump");
    assert_eq!(sound_scope(&[ModuleId::Osd], &osd_kinds(&[OsdKind::Mic])), Scope::Osd);
    assert_eq!(
        wanted(&[ModuleId::Osd], &osd_kinds(&[OsdKind::Brightness, OsdKind::Dnd])),
        wanted(&[], &OsdConfig::default()),
        "brightness is read on request, do-not-disturb comes from the notifications module"
    );
}

#[test]
fn osd_kinds_bring_their_source() {
    assert_eq!(wanted(&[ModuleId::Osd], &osd_kinds(&[OsdKind::Profile])).dbus, [Domain::Power]);
    assert!(wanted(&[ModuleId::Osd], &osd_kinds(&[OsdKind::Track])).media);
    assert_eq!(
        wanted(&[ModuleId::Osd], &osd_kinds(&[OsdKind::Bluetooth, OsdKind::Profile])).dbus,
        [Domain::Bluetooth, Domain::Power],
        "reading order"
    );
    assert_eq!(
        wanted(&[ModuleId::Osd, ModuleId::Bluetooth], &osd_kinds(&[OsdKind::Bluetooth])).dbus,
        [Domain::Bluetooth],
        "read once for the module and the pill"
    );
}

#[test]
fn kinds_without_the_osd_module_bring_nothing() {
    let every = osd_kinds(&[
        OsdKind::Volume,
        OsdKind::Mic,
        OsdKind::Brightness,
        OsdKind::Bluetooth,
        OsdKind::Dnd,
        OsdKind::Profile,
        OsdKind::Layout,
        OsdKind::Track,
    ]);
    let modules = [ModuleId::Workspaces, ModuleId::Clock];
    assert_eq!(wanted(&modules, &every), wanted(&modules, &OsdConfig::default()));
    assert_eq!(wanted(&modules, &every), wanted(&[], &OsdConfig::default()));
    assert_eq!(sound_scope(&modules, &every), Scope::Bar);
}

/// An `[auto]` key brings the sources its behaviour reads, with no module to ask for them.
#[test]
fn auto_keys_add_their_sources() {
    let with = BarConfig::from_text("modules = [\"clock\"]\n[auto]\npower_saver = 20").unwrap();
    let want = Plan::of(&with).want;
    assert!(want.dbus.contains(&Domain::Battery) && want.dbus.contains(&Domain::Power), "{:?}", want.dbus);
    assert!(!want.notifications, "the bubble is given only while the server already serves");
    let without = BarConfig::from_text("modules = [\"clock\"]").unwrap();
    assert_eq!(Plan::of(&without).want, wanted(&[ModuleId::Clock], &OsdConfig::default()));
    assert!(Plan::of(&without).want.dbus.is_empty());
}

/// A change that starts or stops a source ends the loop like a stop does: the daemon then starts
/// again (`Ending::Restart`), and a failed loop never restarts itself, it exits 1 for the supervisor.
#[test]
fn the_loop_ends_on_a_restart_request() {
    let mut settings = crate::features::settings::SettingsApp::default();
    assert!(keeps_running(false, &settings));
    assert!(!keeps_running(true, &settings), "a stop ends it");
    settings.restart = true;
    assert!(!keeps_running(false, &settings), "a restart request ends it");
    assert_eq!(ending(false, true, false), Ending::Restart);
    assert_eq!(ending(false, false, false), Ending::Exit(0));
    assert_eq!(ending(true, true, false), Ending::Exit(1), "a failed loop is not restarted from inside");
    assert_eq!(ending(false, true, true), Ending::Exit(0), "a stop or the end of the session wins over a pending restart");
}

/// The signal mask outlives `execv`: the new image would never see a SIGTERM if it were left
/// blocked, and the bar could not be stopped.
#[test]
fn exec_self_unblocks_the_signals_first() {
    let blocked = std::thread::spawn(|| {
        shutdown::block_signals().unwrap();
        let before = stop_signals_blocked();
        stop::unblock_stop_signals();
        (before, stop_signals_blocked())
    })
    .join()
    .unwrap();
    assert_eq!(blocked, (true, false));
}

/// Whether the calling thread blocks any of the daemon's stop signals.
fn stop_signals_blocked() -> bool {
    // SAFETY: an empty set and an out-parameter; SIG_BLOCK of an empty set changes nothing.
    unsafe {
        let (mut none, mut now): (libc::sigset_t, libc::sigset_t) = (std::mem::zeroed(), std::mem::zeroed());
        libc::sigemptyset(&mut none);
        libc::pthread_sigmask(libc::SIG_BLOCK, &none, &mut now);
        shutdown::STOP_SIGNALS.iter().any(|s| libc::sigismember(&now, *s) == 1)
    }
}

/// bar.toml's own warning comes apart from the others, for the bubble that says it
/// (`config_errors`): an invalid bar.toml gives it, an absent one or an invalid launcher.toml not.
#[test]
fn settings_hands_bar_toml_s_own_warning() {
    let d = std::env::temp_dir().join(format!("alpheus-settings-own-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    assert_eq!(settings(&d).3, None, "absent");
    std::fs::write(d.join("launcher.toml"), "rowz = 3\n").unwrap();
    assert_eq!(settings(&d).3, None, "launcher.toml is not bar.toml");
    std::fs::write(d.join("bar.toml"), "\nmodles = []\n").unwrap();
    let own = settings(&d).3.expect("invalid bar.toml");
    assert!(own.starts_with("bar.toml invalid: unknown field `modles`") && own.ends_with(", line 2"), "{own}");
    let _ = std::fs::remove_dir_all(&d);
}

/// An idle callback queued outside a dispatch is run by the next one, so the loop does not block
/// while one waits; a callback that keeps queueing itself is bounded; nothing queued, it blocks.
#[test]
fn the_loop_does_not_block_while_an_idle_waits() {
    let mut spins = 0;
    assert_eq!(dispatch_timeout(false, &mut spins), None, "nothing queued: wait for the next event");
    for _ in 0..MAX_IDLE_SPINS {
        assert_eq!(dispatch_timeout(true, &mut spins), Some(Duration::ZERO), "an idle waits: no blocking");
    }
    assert_eq!(dispatch_timeout(true, &mut spins), None, "bounded: the bound ends the spinning");
    assert_eq!(dispatch_timeout(true, &mut spins), Some(Duration::ZERO), "and the count starts again");
}
