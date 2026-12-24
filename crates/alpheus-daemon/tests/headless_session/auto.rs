//! The automatic behaviours on the real compositor: the night light's gamma.

use super::*;

/// The local time of day `minutes` from now, as `HH:MM`. The window of the test is nearly the whole
/// day with its short day half a day away, so the clock is in full night, never on a ramp's edge,
/// whatever the hour the test runs at.
fn hhmm(minutes: i64) -> String {
    let t = alpheus_base::sys::clock::LocalTime::from_epoch(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 + minutes * 60,
    );
    format!("{:02}:{:02}", t.hour, t.minute)
}

/// With `[auto] night_light` the daemon binds the gamma manager and gives the output a control. The
/// harness's sway is wlroots' headless backend, whose outputs have no gamma table to write: it
/// answers `failed`, which is the proof the control exists and the refusal is taken (a fixed line,
/// the daemon alive). A real output accepts the same control and the table.
#[test]
#[ignore = "headless sway (nix develop)"]
fn night_light_gives_the_output_a_gamma_control_on_sway() {
    let sway = Sway::start("night-light", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let toml = format!("[auto]\nnight_light = {{ from = \"{}\", to = \"{}\" }}\n", hhmm(12 * 60 + 10), hhmm(12 * 60 - 10));
    let mut d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&toml), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("night light: a gamma control failed", DELAY), "the output got a control: {:?}", d.log());
    assert!(!d.log().iter().any(|l| l.contains("offers no gamma control")), "the global is there: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(500)), None, "a refused control does not end the daemon");
}

/// Without the key the manager is not bound: nothing about the night light is ever logged.
#[test]
#[ignore = "headless sway (nix develop)"]
fn without_the_key_no_gamma_is_bound() {
    let sway = Sway::start("night-light-off", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let d = start_daemon(&sway);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert_eq!(d.log().into_iter().find(|l| l.contains("night light:")), None, "{:?}", d.log());
}

/// The control center's `night-light` over the socket. Without the key there is no row (`off`) and a
/// choice is refused; with it, the headless output refuses gamma, so the row says `in use` and a
/// choice is refused again, never applied.
#[test]
#[ignore = "headless sway (nix develop)"]
fn night_light_round_trip() {
    use alpheus_common::launcher_ipc::verbs::night_set::NightSet;
    let sway = Sway::start("night-light-ask", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let d = start_daemon(&sway);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert_eq!(launcher(&sway, &Request::NightLight), Reply::NightLight("off\n".into()));
    assert!(matches!(launcher(&sway, &Request::NightLightSet(NightSet::Off)), Reply::Error(_)));
    drop(d);
    let toml = format!("[auto]\nnight_light = {{ from = \"{}\", to = \"{}\" }}\n", hhmm(12 * 60 + 10), hhmm(12 * 60 - 10));
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&toml), ..DaemonOptions::default() });
    assert!(d.wait_for("night light: a gamma control failed", DELAY), "{:?}", d.log());
    assert_eq!(launcher(&sway, &Request::NightLight), Reply::NightLight("auto\nin-use yes\n".into()));
    assert!(matches!(launcher(&sway, &Request::NightLightSet(NightSet::On)), Reply::Error(_)));
}
