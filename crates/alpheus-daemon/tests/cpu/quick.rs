use super::*;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::quick::QuickVerb;
use common::drive::{fake_backlight, forty_networks, start, wifi_bar};
use common::{FakeNetworkManager, PrivateBus, PwDump, UUID_HOME, fake_stdin_recorder, launcher};
use std::time::Instant;

/// Total CPU of the quick panel opening at its first row.
const QUICK_OPEN_CPU_MAX: Duration = Duration::from_millis(22); // median 2 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 9.5 ms on the X230t (2026-12-03)

/// Total CPU of the panel opening on the Wi-Fi detail with 40 access points.
const WIFI_DETAIL_CPU_MAX: Duration = Duration::from_millis(25); // median 4.5 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 12.5 ms on the X230t (2026-12-03)

/// The saved profiles the fake NetworkManager has listed so far: the panel's VPN row and the
/// Wi-Fi detail each list them once per open (`drive::detail_read`).
fn listings(nm: &FakeNetworkManager) -> usize {
    nm.calls().iter().filter(|c| c.starts_with("ListConnections ")).count()
}

/// The quick panel on 40 access points, as two gestures: the panel opened at its first row, then
/// closed and opened again on the Wi-Fi detail (`--quick wifi`), to the second listing of the
/// saved profiles (the detail's own, which comes last). The wait polls the fake bus's call log
/// from the test (1 ms), never the daemon. The wait ends at the detail's listing, a bit before the
/// detail is drawn. Past the detail's last read the panel draws its 32 rows
/// and nothing is logged, so the 500 ms settle outlasts it and the second "quick shown" is read
/// once after the stop.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn wifi_detail_forty_networks_cpu() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cpu-wifi");
    let nm = FakeNetworkManager::serve(&bus, forty_networks(), vec![(UUID_HOME.into(), "Reseau-Test-03".into())]);
    let backlight = fake_backlight("cpu-wifi-backlight");
    let (sway, _hypr, d) = start("cpu-wifi", 1, &bus, None, Some(&wifi_bar(&backlight.0)), PwDump::Fifo);
    fake_stdin_recorder(&sway, "nmcli");
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(2));

    let sampler = common::cpu::Sampler::start(d.pid());
    let t0 = Instant::now();
    assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Top)), Reply::Done);
    let wait = d.wait_for_since("quick shown", t0, DELAY);
    assert!(wait.is_some(), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(500));
    let g = sampler.stop();
    report("quick panel open", &g, wait);
    check("quick panel open", &g, QUICK_OPEN_CPU_MAX);

    assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Top)), Reply::Done);
    assert!(d.wait_for("popup closed", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));

    let before = listings(&nm);
    let sampler = common::cpu::Sampler::start(d.pid());
    let t0 = Instant::now();
    assert_eq!(launcher(&sway, &Request::Quick(QuickVerb::Wifi)), Reply::Done);
    let wait = loop {
        if listings(&nm) >= before + 2 {
            break Some(t0.elapsed());
        }
        if t0.elapsed() > DELAY {
            break None;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    assert!(wait.is_some(), "the Wi-Fi detail was not read: {} listings: {:?}", listings(&nm) - before, d.log());
    std::thread::sleep(Duration::from_millis(500));
    let g = sampler.stop();
    assert_eq!(d.count("quick shown"), 2, "the panel did not open on the detail within the window: {:?}", d.log());
    report("Wi-Fi detail, 40 networks", &g, wait);
    check("Wi-Fi detail, 40 networks", &g, WIFI_DETAIL_CPU_MAX);
}
