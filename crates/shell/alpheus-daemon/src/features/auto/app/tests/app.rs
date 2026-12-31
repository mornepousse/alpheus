use crate::features::auto::app::{Ask, AutoApp, Ctx, carry_out, ctx_for};
use crate::startup::feed::messages;
use alpheus_bar::state::msg::Msg;
use alpheus_base::sys::clock::LocalTime;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::temp_path::TempPath;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_sources::power::profile::Profile;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_sources::resources::sample::Sample;
use alpheus_sources_dbus::nm::uplink::Uplink;
use alpheus_sources_dbus::session::system_state::SystemState;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::notify_view::NotifyView;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::power_state::PowerState;

/// One message of every variant. The match is exhaustive: a new variant breaks this build until
/// the list covers it.
fn every_msg() -> Vec<Msg> {
    let all = vec![
        Msg::Compositor(None),
        Msg::Clock(LocalTime { year: 2026, month: 12, day: 14, weekday: 0, hour: 9, minute: 0, second: 0 }),
        Msg::Sound(None),
        Msg::Network(None),
        Msg::Bluetooth(None),
        Msg::Battery(None),
        Msg::Profile(None),
        Msg::Wifi { open: None, state: None },
        Msg::Bt { open: None, state: None },
        Msg::Vpn { open: None, state: None },
        Msg::Units(None),
        Msg::Uplink(Uplink::Offline),
        Msg::UnitsRead,
        Msg::UserUnits(None),
        Msg::Resources(Sample::default()),
        Msg::Tray(Vec::new()),
        Msg::Media(None),
        Msg::Notifications(NotifyView { unread: 0, dnd: false, serving: true }),
        Msg::Timer(None),
        Msg::Custom(Vec::new()),
    ];
    for m in &all {
        match m {
            Msg::Compositor(_)
            | Msg::Clock(_)
            | Msg::Sound(_)
            | Msg::Network(_)
            | Msg::Bluetooth(_)
            | Msg::Battery(_)
            | Msg::Profile(_)
            | Msg::Wifi { .. }
            | Msg::Bt { .. }
            | Msg::Vpn { .. }
            | Msg::Units(_)
            | Msg::Uplink(_)
            | Msg::UnitsRead
            | Msg::UserUnits(_)
            | Msg::Resources(_)
            | Msg::Tray(_)
            | Msg::Media(_)
            | Msg::Notifications(_)
            | Msg::Timer(_)
            | Msg::Custom(_) => {}
        }
    }
    all
}

#[test]
fn nothing_configured_holds_nothing() {
    let mut auto = AutoApp::new(&BarConfig::default());
    assert!(auto.idle(), "no key, no machine");
    for m in every_msg() {
        assert!(auto.feed(&m, &Ctx::default()).is_empty(), "{m:?}");
    }
}

/// A backlight at `level` percent of 100, under a temporary `backlight_dir`.
fn backlight(name: &str, level: u8) -> TempPath {
    let dir = TempPath::dir(name).below("intel_backlight");
    std::fs::create_dir_all(&*dir).unwrap();
    std::fs::write(dir.join("brightness"), format!("{level}\n")).unwrap();
    std::fs::write(dir.join("max_brightness"), "100\n").unwrap();
    dir
}

fn config(dir: &TempPath) -> BarConfig {
    let mut c = BarConfig::default();
    c.auto.power_saver = Some(20);
    c.osd.backlight_dir = dir.parent().unwrap().to_path_buf();
    c
}

fn battery(percent: u8, charge: Charge) -> Msg {
    Msg::Battery(Some(PowerState { laptop: Some(Battery { percent, charge }), ..PowerState::default() }))
}

fn profile(active: Profile) -> Msg {
    Msg::Profile(Some(ProfileState { active: Some(active), offered: Profile::ALL.to_vec() }))
}

/// One message through what the glue does: the context, the machines, then the commands.
fn step(auto: &mut AutoApp, config: &BarConfig, exec: &FakeExecutor, serving: bool, m: &Msg) -> Vec<Incoming> {
    let ctx = ctx_for(auto, config, m);
    carry_out(exec, auto.feed(m, &ctx), serving)
        .into_iter()
        .filter_map(|ask| match ask {
            Ask::Bubble(n) => Some(n),
            _ => None,
        })
        .collect()
}

/// One publish of the D-Bus thread: the battery, then the profile, as `sources::dbus::messages` sends.
fn publish(auto: &mut AutoApp, config: &BarConfig, exec: &FakeExecutor, serving: bool, b: Msg, p: Msg) -> Vec<Incoming> {
    let mut bubbles = step(auto, config, exec, serving, &b);
    bubbles.extend(step(auto, config, exec, serving, &p));
    bubbles
}

#[test]
fn the_edge_runs_the_two_commands_and_one_bubble() {
    let dir = backlight("auto-edge", 60);
    let c = config(&dir);
    let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
    exec.ok("powerprofilesctl set power-saver", "");
    exec.ok("brightnessctl --class=backlight --device=intel_backlight set 55%", "");
    let balanced = || profile(Profile::Balanced);
    assert!(publish(&mut auto, &c, &exec, true, battery(21, Charge::Discharging), balanced()).is_empty());
    assert_eq!(exec.calls(), Vec::<String>::new(), "above the threshold");
    let bubbles = publish(&mut auto, &c, &exec, true, battery(20, Charge::Discharging), balanced());
    assert_eq!(exec.calls(), ["powerprofilesctl set power-saver", "brightnessctl --class=backlight --device=intel_backlight set 55%"]);
    assert_eq!(bubbles.len(), 1);
    assert_eq!(bubbles[0].summary, "Power saving");
    assert_eq!(bubbles[0].body, "Battery at 20 %: power saver on, screen dimmed");
    assert!(publish(&mut auto, &c, &exec, true, battery(19, Charge::Discharging), balanced()).is_empty());
    assert_eq!(exec.calls().len(), 2, "once");
}

/// The first publish below the threshold carries the profile too: the machine must see both, or it
/// would dim the screen, disarm, and never set power-saver.
#[test]
fn the_first_publish_below_the_threshold_sets_the_profile_too() {
    let dir = backlight("auto-first", 60);
    let c = config(&dir);
    let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
    exec.ok("powerprofilesctl set power-saver", "");
    exec.ok("brightnessctl --class=backlight --device=intel_backlight set 55%", "");
    let state = SystemState {
        battery: Some(PowerState { laptop: Some(Battery { percent: 15, charge: Charge::Discharging }), ..PowerState::default() }),
        power: Some(ProfileState { active: Some(Profile::Balanced), offered: Profile::ALL.to_vec() }),
        ..SystemState::default()
    };
    for m in messages(Some(state)) {
        step(&mut auto, &c, &exec, true, &m);
    }
    assert_eq!(exec.calls()[0], "powerprofilesctl set power-saver");
    assert_eq!(exec.calls().len(), 2);
}

#[test]
fn without_power_profiles_daemon_the_brightness_still_goes() {
    let dir = backlight("auto-noppd", 60);
    let c = config(&dir);
    let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
    exec.ok("brightnessctl --class=backlight --device=intel_backlight set 55%", "");
    let state = SystemState {
        battery: Some(PowerState { laptop: Some(Battery { percent: 15, charge: Charge::Discharging }), ..PowerState::default() }),
        ..SystemState::default()
    };
    for m in messages(Some(state)) {
        step(&mut auto, &c, &exec, true, &m);
    }
    assert_eq!(exec.calls(), ["brightnessctl --class=backlight --device=intel_backlight set 55%"]);
}

#[test]
fn the_mains_restore_runs_the_saved_values() {
    let dir = backlight("auto-mains", 60);
    let c = config(&dir);
    let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
    exec.ok("powerprofilesctl set balanced", "");
    exec.ok("brightnessctl --class=backlight --device=intel_backlight set 60%", "");
    publish(&mut auto, &c, &exec, true, battery(20, Charge::Discharging), profile(Profile::Balanced));
    publish(&mut auto, &c, &exec, true, battery(20, Charge::Discharging), profile(Profile::PowerSaver));
    std::fs::write(dir.join("brightness"), "55\n").unwrap();
    let bubbles = publish(&mut auto, &c, &exec, true, battery(25, Charge::Charging), profile(Profile::PowerSaver));
    assert_eq!(exec.calls()[2..], ["powerprofilesctl set balanced", "brightnessctl --class=backlight --device=intel_backlight set 60%"]);
    assert!(bubbles.is_empty(), "no bubble for a restore");
}

#[test]
fn no_bubble_without_the_server() {
    let dir = backlight("auto-quiet", 60);
    let c = config(&dir);
    let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
    exec.ok("powerprofilesctl set power-saver", "");
    exec.ok("brightnessctl --class=backlight --device=intel_backlight set 55%", "");
    let bubbles = publish(&mut auto, &c, &exec, false, battery(20, Charge::Discharging), profile(Profile::Balanced));
    assert!(bubbles.is_empty(), "the name is not held: dropped");
    assert_eq!(exec.calls().len(), 2, "the commands ran all the same");
    let again = publish(&mut auto, &c, &exec, true, battery(19, Charge::Discharging), profile(Profile::PowerSaver));
    assert!(again.is_empty(), "never retried");
}

#[test]
fn the_backlight_is_read_only_when_the_reading_can_matter() {
    let dir = backlight("auto-read", 60);
    let c = config(&dir);
    let read = |auto: &mut AutoApp, b: Msg| {
        let exec = FakeExecutor::new();
        exec.ok("powerprofilesctl set power-saver", "");
        exec.ok("brightnessctl --class=backlight --device=intel_backlight set 55%", "");
        step(auto, &c, &exec, true, &b);
        ctx_for(auto, &c, &profile(Profile::Balanced)).backlight
    };
    let mut auto = AutoApp::new(&c);
    assert_eq!(read(&mut auto, battery(50, Charge::Discharging)), None, "above the threshold, nothing saved");
    assert_eq!(read(&mut auto, battery(20, Charge::Charging)), None, "on mains, nothing saved");
    assert_eq!(read(&mut auto, battery(20, Charge::Discharging)), Some(("intel_backlight".to_string(), 60)), "the edge");
    assert_eq!(ctx_for(&auto, &c, &battery(20, Charge::Discharging)).backlight, None, "never for the battery message itself");
    let off = BarConfig { osd: c.osd.clone(), ..BarConfig::default() };
    let mut idle = AutoApp::new(&off);
    assert_eq!(read(&mut idle, battery(10, Charge::Discharging)), None, "no machine, no read");
}

#[test]
fn a_profile_changed_by_hand_is_not_restored() {
    let dir = backlight("auto-hand", 60);
    let c = config(&dir);
    let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
    exec.ok("powerprofilesctl set power-saver", "");
    exec.ok("brightnessctl --class=backlight --device=intel_backlight set 55%", "");
    exec.ok("brightnessctl --class=backlight --device=intel_backlight set 60%", "");
    let low = || battery(20, Charge::Discharging);
    publish(&mut auto, &c, &exec, true, low(), profile(Profile::Balanced));
    publish(&mut auto, &c, &exec, true, low(), profile(Profile::PowerSaver));
    publish(&mut auto, &c, &exec, true, low(), profile(Profile::Performance));
    publish(&mut auto, &c, &exec, true, low(), profile(Profile::PowerSaver));
    std::fs::write(dir.join("brightness"), "55\n").unwrap();
    publish(&mut auto, &c, &exec, true, battery(25, Charge::Charging), profile(Profile::PowerSaver));
    assert_eq!(exec.calls()[2..], ["brightnessctl --class=backlight --device=intel_backlight set 60%"], "the brightness only");
}

#[test]
fn a_coarse_backlight_is_restored_though_it_reads_back_off_the_level_set() {
    let dir = backlight("auto-coarse", 60);
    std::fs::write(dir.join("brightness"), "6\n").unwrap();
    std::fs::write(dir.join("max_brightness"), "10\n").unwrap();
    let c = config(&dir);
    let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
    exec.ok("powerprofilesctl set power-saver", "");
    exec.ok("brightnessctl --class=backlight --device=intel_backlight set 55%", "");
    exec.ok("brightnessctl --class=backlight --device=intel_backlight set 60%", "");
    publish(&mut auto, &c, &exec, true, battery(20, Charge::Discharging), profile(Profile::PowerSaver));
    // 55 % asked, the device's scale has only tens: it stands at 60 % (6 of 10) and was moved by nobody.
    publish(&mut auto, &c, &exec, true, battery(30, Charge::Charging), profile(Profile::PowerSaver));
    assert_eq!(exec.calls().last().unwrap(), "brightnessctl --class=backlight --device=intel_backlight set 60%");
}

/// A bubble tells only what started: the profile, the dimming, both, or nothing.
#[test]
fn the_bubble_describes_only_what_started() {
    let profile_cmd = "powerprofilesctl set power-saver";
    let dim_cmd = "brightnessctl --class=backlight --device=intel_backlight set 55%";
    for (ok, expected) in [
        (vec![profile_cmd, dim_cmd], Some("Battery at 20 %: power saver on, screen dimmed")),
        (vec![profile_cmd], Some("Battery at 20 %: power saver on")),
        (vec![dim_cmd], Some("Battery at 20 %: screen dimmed")),
        (vec![], None),
    ] {
        let dir = backlight("auto-started", 60);
        let c = config(&dir);
        let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
        for cmd in &ok {
            exec.ok(cmd, "");
        }
        let bubbles = publish(&mut auto, &c, &exec, true, battery(20, Charge::Discharging), profile(Profile::Balanced));
        assert_eq!(exec.calls().len(), 2, "both were tried: {ok:?}");
        assert_eq!(bubbles.iter().map(|b| b.body.as_str()).collect::<Vec<_>>(), expected.into_iter().collect::<Vec<_>>(), "{ok:?}");
    }
}

fn auto_config(text: &str) -> BarConfig {
    BarConfig::from_text(text).unwrap_or_else(|e| panic!("fixture: {e}"))
}

#[test]
fn the_machines_follow_the_keys_in_place() {
    let mut auto = AutoApp::new(&auto_config(r#"modules = ["battery", "volume", "media"]"#));
    assert!(auto.idle());
    auto.sync(&auto_config("modules = [\"battery\", \"volume\", \"media\"]\n[auto]\npower_saver = 20\nheadset_pause = true"));
    assert!(!auto.idle() && auto.power.is_some() && auto.headset.is_some());
    auto.sync(&auto_config("modules = [\"battery\", \"volume\", \"media\"]\n[auto]\nheadset_pause = true"));
    assert!(auto.power.is_none() && auto.headset.is_some(), "the saver off drops its machine, the headset's stays");
    auto.sync(&auto_config(r#"modules = ["battery", "volume", "media"]"#));
    assert!(auto.idle(), "no key: no message is read");
}

#[test]
fn a_new_threshold_keeps_what_the_saver_did() {
    let config = auto_config("modules = [\"battery\"]\n[auto]\npower_saver = 20");
    let mut auto = AutoApp::new(&config);
    let state = ProfileState { active: Some(Profile::Balanced), offered: Profile::ALL.to_vec() };
    let low = Some(Battery { percent: 15, charge: Charge::Discharging });
    let acts = auto.power.as_mut().unwrap().battery(low, Some(false), &state, None);
    assert!(acts.profile.is_some(), "the saver acted at 15 %");
    auto.sync(&auto_config("modules = [\"battery\"]\n[auto]\npower_saver = 30"));
    let charging = Some(Battery { percent: 16, charge: Charge::Charging });
    let saver = ProfileState { active: Some(Profile::PowerSaver), offered: Profile::ALL.to_vec() };
    let back = auto.power.as_mut().unwrap().battery(charging, Some(true), &saver, None);
    assert_eq!(back.profile, Some(Profile::Balanced), "the charger puts back what was there before: the saver was kept");
    assert_eq!(auto.power.as_ref().unwrap().threshold(), 30);
}
