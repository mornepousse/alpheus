use super::*;
use alpheus_common::displays::wire::trial_state::TrialState;
use common::displays::outputs_snapshot;
use common::drive::hotplug_profiles;
use std::time::Instant;

/// Total CPU of one output plugged, its profile applied.
const PLUG_CPU_MAX: Duration = Duration::from_millis(21); // median 0.6 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 1.7 ms on the X230t (2026-12-03)

/// Total CPU of the same output unplugged.
const UNPLUG_CPU_MAX: Duration = Duration::from_millis(21); // median 0.2 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 0.9 ms on the X230t (2026-12-03)

/// After the log line: the profile is applied once the 500 ms debounce ends (`control::DEBOUNCE`),
/// and nothing is logged for it, so the settle must outlast it. The debounce is armed on the
/// output's `done` event (`control.rs`), which precedes the logged line (the bar is placed on the
/// same event, later), so the apply lands at most 500 ms plus its own time after the line: 1.2 s
/// leaves margin for a loaded machine, and the snapshot after each stop proves it was enough.
const SETTLE: Duration = Duration::from_millis(1200);

const BAR: &str = "modules = [\"workspaces\", \"window\", \"displays\", \"clock\"]\n";

/// One hotplug cycle on `hotplug_profiles`, as two gestures of its own: `create_output` to the
/// new bar's "bar placed on" (the plug applies the Desk profile), then `unplug` to "bar removed
/// from" (the unplug applies the lone profile, moving HEADLESS-1 back to (0, 0)). The memory test waits on daemon snapshots;
/// those requests would be the daemon's own work inside the measure, so the waits here are log
/// lines (1 ms) and the snapshot (the profile applied, one head left) is read once after each
/// sampler stopped. Each gesture settles past the profile's 500 ms debounce, which logs nothing.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn output_plug_and_unplug_cpu() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cpu-hotplug");
    let sway = Sway::start("cpu-hotplug", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("displays.toml"),
        "[[profile]]\nname = \"Elsewhere\"\n[[profile.display]]\ndescription = \"Nobody P0 X0\"\nmode = \"640x480@60\"\nplacement = { x = 0, y = 0 }\n",
    )
    .unwrap();
    let options = DaemonOptions { bar_toml: Some(BAR), system_bus: Some(&bus.address), ..DaemonOptions::default() };
    let d = common::start_daemon_with(&sway, &options);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let first = outputs_snapshot(&sway, &d, 1..=1).outputs[0].description.clone();
    assert!(d.wait_for("displays: no profile for these screens", DELAY), "{:?}", d.log());
    std::fs::write(config.join("displays.toml"), hotplug_profiles(&first, 3)).unwrap();
    std::thread::sleep(Duration::from_secs(2));

    let sampler = common::cpu::Sampler::start(d.pid());
    let t0 = Instant::now();
    sway.command("create_output");
    let wait = d.wait_for_since("bar placed on HEADLESS-2", t0, DELAY);
    assert!(wait.is_some(), "{:?}", d.log());
    std::thread::sleep(SETTLE);
    let g = sampler.stop();
    // One snapshot, after the sampler stopped: the layout is the applied profile's, so the apply
    // happened inside the window (a late apply fails here instead of passing a poll).
    let s = outputs_snapshot(&sway, &d, 2..=2);
    assert!(
        s.trial == TrialState::None
            && s.outputs
                .iter()
                .all(|o| o.active.as_ref().is_some_and(|a| (a.x, a.y) == if o.name == "HEADLESS-1" { (1920, 0) } else { (0, 0) })),
        "the profile was not applied within the window: {s:?} {:?}",
        d.log()
    );
    report("output plugged", &g, wait);
    check("output plugged", &g, PLUG_CPU_MAX);

    let plugged = s.outputs.iter().find(|o| o.name != "HEADLESS-1").expect("the plugged head").name.clone();
    let sampler = common::cpu::Sampler::start(d.pid());
    let t0 = Instant::now();
    sway.command(&format!("output {plugged} unplug"));
    let wait = d.wait_for_since("bar removed from", t0, DELAY);
    assert!(wait.is_some(), "{:?}", d.log());
    std::thread::sleep(SETTLE);
    let g = sampler.stop();
    // One snapshot after the stop: one head, no trial, and HEADLESS-1 at the origin again, where the
    // lone profile's apply puts it at the debounce's end (sway leaves it at (1920, 0) for 500 ms), so
    // the post-debounce work is inside the window.
    let s = outputs_snapshot(&sway, &d, 1..=1);
    assert!(
        s.trial == TrialState::None && s.outputs[0].active.as_ref().is_some_and(|a| (a.x, a.y) == (0, 0)),
        "the unplug's debounce was not over within the window: {s:?} {:?}",
        d.log()
    );
    report("output unplugged", &g, wait);
    check("output unplugged", &g, UNPLUG_CPU_MAX);
}
