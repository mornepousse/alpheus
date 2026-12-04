use super::*;
use common::Peer;
use common::drive::{notify, wait_for_the_notification_server};
use std::time::Instant;

/// Total CPU of twenty notifications over one second.
const NOTIFICATIONS_CPU_MAX: Duration = Duration::from_millis(28); // median 7.6 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 33.3 ms on the X230t (2026-12-03)

const BAR: &str = "modules = [\"workspaces\", \"window\", \"notifications\", \"clock\"]\n";

/// Twenty notifications 50 ms apart, urgencies 0, 1 and 2 in turn, each expiring after 5 s (so the
/// stack stays up through the gesture), then 500 ms of settle. Only four bubbles are drawn: the
/// repaints stop at "bubbles shown: 4", so the last notification has no line of its own; `wait` is
/// the first `Notify` to the first bubble.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn twenty_notifications_in_a_second_cpu() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cpu-notify");
    let session = PrivateBus::start("cpu-notify-session");
    let (_sway, _hypr, d) = common::drive::start("cpu-notify", 1, &bus, Some(&session), Some(BAR), PwDump::Silent);
    wait_for_the_notification_server(&session);
    let client = Peer::connect(&session);
    std::thread::sleep(Duration::from_secs(2)); // the start-up grace
    let sampler = common::cpu::Sampler::start(d.pid());
    let t0 = Instant::now();
    let mut wait = None;
    for i in 0..20u32 {
        notify(&client, "Monitor", &format!("Message {i}"), (i % 3) as u8, 5_000);
        // Until the next notification: the first bubble's line, looked for every millisecond.
        let next = t0 + Duration::from_millis(50) * (i + 1);
        while Instant::now() < next {
            if wait.is_none() && d.count("bubbles shown:") > 0 {
                wait = Some(t0.elapsed());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    assert!(wait.is_some(), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(500));
    let g = sampler.stop();
    report("twenty notifications", &g, wait);
    check("twenty notifications", &g, NOTIFICATIONS_CPU_MAX);
}
