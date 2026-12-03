use super::*;
use common::drive::OSD_BAR;
use common::{AG06_SINK, pw_dump_send, volume_delta, wait_for_pid_file};
use std::time::Instant;

/// Total CPU of the daemon over a held volume key (30 deltas).
const VOLUME_DAEMON_CPU_MAX: Duration = Duration::from_millis(25); // median 4.4 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 16.1 ms on the X230t (2026-12-03)

/// Total CPU of the fake `pw-dump` over the same: a `cat` on a pipe, the stand-in for PipeWire's
/// own side, kept to see the pipe's cost.
const VOLUME_PW_DUMP_CPU_MAX: Duration = Duration::from_millis(21); // median 0.2 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 0.9 ms on the X230t (2026-12-03)

const KEY_REPEAT: Duration = Duration::from_millis(33);

/// A volume key held: 30 deltas of `pw-dump -m`, 33 ms apart (a key repeat at 30 Hz), each moving
/// the volume by one percent, the OSD pill coming up on the first. The daemon and the fake
/// `pw-dump` are sampled together and reported apart.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn volume_key_held_burst_cpu() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cpu-volume");
    let (sway, _hypr, d) = common::drive::start("cpu-volume", 1, &bus, None, Some(OSD_BAR), PwDump::Fifo);
    assert!(d.wait_for("osd: sound baseline", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(1300)); // the start-up grace
    let pw_pid = wait_for_pid_file(&sway.runtime.join("pw-dump.pid"), DELAY) as u32;
    let daemon = common::cpu::Sampler::start(d.pid());
    let pw_dump = common::cpu::Sampler::start(pw_pid);
    let t0 = Instant::now();
    let mut wait = None;
    for i in 0..30u32 {
        pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 50 + i, false));
        // Until the next key repeat: the pill's line, looked for every millisecond.
        let next = t0 + KEY_REPEAT * (i + 1);
        while Instant::now() < next {
            if wait.is_none() && d.count("osd surface on") > 0 {
                wait = Some(t0.elapsed());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let wait = wait.or_else(|| d.wait_for_since("osd surface on", t0, DELAY));
    assert!(wait.is_some(), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(500));
    let (g, pw) = (daemon.stop(), pw_dump.stop());
    report("volume key held, daemon", &g, wait);
    report("volume key held, fake pw-dump", &pw, None);
    check("volume key held, daemon", &g, VOLUME_DAEMON_CPU_MAX);
    check_threads("volume key held, fake pw-dump", &pw, VOLUME_PW_DUMP_CPU_MAX, 1);
}
