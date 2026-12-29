//! What the bar costs the compositor: the resources module at a one-second interval, so a figure
//! changes every second and the bar is drawn again, for 20 s. Measured, never budgeted: it is a
//! comparison between two builds (the damage of a frame, `surface/damage.rs`), run back to back.

use super::*;
use common::drive;

const BAR: &str = "modules = [\"resources\"]\n[resources]\ninterval = 1\n";

const WINDOW: Duration = Duration::from_secs(20);

/// The compositor's PID, from its socket's name (`sway-ipc.<uid>.<pid>.sock`): the one this test's
/// harness started, never another.
fn compositor_pid(ipc: &std::path::Path) -> u32 {
    let name = ipc.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let pid = name.split('.').nth(2).and_then(|p| p.parse::<u32>().ok()).unwrap_or_else(|| panic!("no pid in {name}"));
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    assert_eq!(comm.trim(), "sway", "the socket's pid is not the harness's compositor");
    pid
}

#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn resources_every_second_cpu_of_the_daemon_and_the_compositor() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cpu-damage");
    let (sway, _hypr, d) = drive::start("cpu-damage", 1, &bus, None, Some(BAR), PwDump::Silent);
    std::thread::sleep(Duration::from_secs(3)); // configured, drawn, the first readings in
    let compositor = common::cpu::Sampler::start(compositor_pid(&sway.ipc));
    let daemon = common::cpu::Sampler::start(d.pid());
    std::thread::sleep(WINDOW);
    let (daemon, compositor) = (daemon.stop(), compositor.stop());
    report("bar damage, daemon", &daemon, None);
    report("bar damage, compositor", &compositor, None);
}
