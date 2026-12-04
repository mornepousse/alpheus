use super::*;

/// Total CPU of the start.
const STARTUP_CPU_MAX: Duration = Duration::from_millis(25); // median 4.9 ms of three runs on pc-simu (2026-12-02), twice it or +20 ms: catches a doubling, not noise; 9.9 ms on the X230t (2026-12-03)

/// Total CPU of one theme change on three bars.
const THEME_CPU_MAX: Duration = Duration::from_millis(21); // median 0.3 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 1.4 ms on the X230t (2026-12-03)

const BAR: &str = "modules = [\"workspaces\", \"window\", \"clock\"]\n";

/// From the spawn to `bar placed` on the third output: every font, buffer and thread the daemon
/// builds. The sampler starts right after `spawn_daemon_with` returns (the spawn), before the wait
/// for the config line (`assert_config_taken`), so the whole start is inside it.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn startup_cpu_on_three_outputs() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cpu-startup");
    let sway = Sway::start("cpu-startup", 3);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let d = spawn_daemon_with(
        &sway,
        &DaemonOptions { bar_toml: Some(BAR), system_bus: Some(&bus.address), pw_dump: PwDump::Silent, ..DaemonOptions::default() },
    );
    let mut d = d;
    let sampler = common::cpu::Sampler::start_at_spawn(d.pid());
    d.assert_config_taken();
    assert!(d.wait_for("bar placed on HEADLESS-3", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(500));
    let g = sampler.stop();
    report("startup, 3 outputs", &g, None);
    check("startup, 3 outputs", &g, STARTUP_CPU_MAX);
}

/// A theme file written, every bar repainted in the new colours.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn theme_change_repaints_three_outputs_cpu() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cpu-theme");
    let (sway, _hypr, d) = common::drive::start("cpu-theme", 3, &bus, None, Some(BAR), PwDump::Silent);
    std::thread::sleep(Duration::from_secs(2));
    let sampler = common::cpu::Sampler::start(d.pid());
    write_atomically(&sway.runtime.join("config/alpheus"), "theme.toml", "theme = \"gruvbox\"\nmode = \"dark\"\n");
    assert!(d.wait_for("theme reloaded: gruvbox, dark", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(500));
    let g = sampler.stop();
    report("theme change, 3 outputs", &g, None);
    check("theme change, 3 outputs", &g, THEME_CPU_MAX);
}
