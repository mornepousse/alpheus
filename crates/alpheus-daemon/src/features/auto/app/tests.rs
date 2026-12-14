use super::*;
use crate::clock::LocalTime;
use crate::features::battery::{Battery, Charge, PowerState};
use crate::notify::NotifyView;
use crate::system::{Profile, ProfileState, Sample};
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::temp_path::TempPath;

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
        Msg::UnitsRead,
        Msg::UserUnits(None),
        Msg::Resources(Sample::default()),
        Msg::Tray(Vec::new()),
        Msg::Media(None),
        Msg::Notifications(NotifyView { unread: 0, dnd: false, serving: true }),
        Msg::Timer(None),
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
            | Msg::UnitsRead
            | Msg::UserUnits(_)
            | Msg::Resources(_)
            | Msg::Tray(_)
            | Msg::Media(_)
            | Msg::Notifications(_)
            | Msg::Timer(_) => {}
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
}

#[test]
fn the_edge_runs_the_two_commands_and_one_bubble() {
    let dir = backlight("auto-edge", 60);
    let c = config(&dir);
    let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
    exec.ok("powerprofilesctl set power-saver", "");
    exec.ok("brightnessctl --class=backlight --device=intel_backlight set 55%", "");
    assert!(step(&mut auto, &c, &exec, true, &profile(Profile::Balanced)).is_empty());
    assert!(step(&mut auto, &c, &exec, true, &battery(21, Charge::Discharging)).is_empty());
    assert_eq!(exec.calls(), Vec::<String>::new(), "above the threshold");
    let bubbles = step(&mut auto, &c, &exec, true, &battery(20, Charge::Discharging));
    assert_eq!(exec.calls(), ["powerprofilesctl set power-saver", "brightnessctl --class=backlight --device=intel_backlight set 55%"]);
    assert_eq!(bubbles.len(), 1);
    assert_eq!(bubbles[0].summary, "Power saving");
    assert_eq!(bubbles[0].body, "Battery at 20 %: power saver on, screen dimmed");
    assert!(step(&mut auto, &c, &exec, true, &battery(19, Charge::Discharging)).is_empty());
    assert_eq!(exec.calls().len(), 2, "once");
}

#[test]
fn the_mains_restore_runs_the_saved_values() {
    let dir = backlight("auto-mains", 60);
    let c = config(&dir);
    let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
    step(&mut auto, &c, &exec, true, &profile(Profile::Balanced));
    step(&mut auto, &c, &exec, true, &battery(20, Charge::Discharging));
    step(&mut auto, &c, &exec, true, &profile(Profile::PowerSaver));
    std::fs::write(dir.join("brightness"), "55\n").unwrap();
    let bubbles = step(&mut auto, &c, &exec, true, &battery(25, Charge::Charging));
    assert_eq!(exec.calls()[2..], ["powerprofilesctl set balanced", "brightnessctl --class=backlight --device=intel_backlight set 60%"]);
    assert!(bubbles.is_empty(), "no bubble for a restore");
}

#[test]
fn no_bubble_without_the_server() {
    let dir = backlight("auto-quiet", 60);
    let c = config(&dir);
    let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
    step(&mut auto, &c, &exec, false, &profile(Profile::Balanced));
    let bubbles = step(&mut auto, &c, &exec, false, &battery(20, Charge::Discharging));
    assert!(bubbles.is_empty(), "the name is not held: dropped");
    assert_eq!(exec.calls().len(), 2, "the commands ran all the same");
    assert!(step(&mut auto, &c, &exec, true, &battery(19, Charge::Discharging)).is_empty(), "never retried");
}

#[test]
fn the_backlight_is_read_for_a_battery_message_of_a_power_saver_only() {
    let dir = backlight("auto-read", 60);
    let c = config(&dir);
    let auto = AutoApp::new(&c);
    assert_eq!(ctx_for(&auto, &c, &battery(50, Charge::Discharging)).backlight, Some(("intel_backlight".to_string(), 60)));
    assert_eq!(ctx_for(&auto, &c, &profile(Profile::Balanced)).backlight, None, "not for another message");
    let off = BarConfig { osd: c.osd.clone(), ..BarConfig::default() };
    let idle = AutoApp::new(&off);
    assert_eq!(ctx_for(&idle, &off, &battery(50, Charge::Discharging)).backlight, None, "no machine, no read");
}

#[test]
fn a_profile_changed_by_hand_is_not_restored() {
    let dir = backlight("auto-hand", 60);
    let c = config(&dir);
    let (mut auto, exec) = (AutoApp::new(&c), FakeExecutor::new());
    step(&mut auto, &c, &exec, true, &profile(Profile::Balanced));
    step(&mut auto, &c, &exec, true, &battery(20, Charge::Discharging));
    step(&mut auto, &c, &exec, true, &profile(Profile::PowerSaver));
    step(&mut auto, &c, &exec, true, &profile(Profile::Performance));
    step(&mut auto, &c, &exec, true, &profile(Profile::PowerSaver));
    std::fs::write(dir.join("brightness"), "55\n").unwrap();
    step(&mut auto, &c, &exec, true, &battery(25, Charge::Charging));
    assert_eq!(exec.calls()[2..], ["brightnessctl --class=backlight --device=intel_backlight set 60%"], "the brightness only");
}
