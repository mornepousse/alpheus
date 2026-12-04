use super::*;
use alpheus_common::launcher_ipc::{Reply, Request, WallpaperVerb};
use common::drive::{setter_alive, setter_pids, wallpaper_burning_setup};
use common::{Backend, launcher};
use std::time::Instant;

/// Total CPU of the Super+X panel opening (40 user entries, 16 states).
const SUPER_X_OPEN_CPU_MAX: Duration = Duration::from_millis(37); // median 16.8 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 34.6 ms on the X230t (2026-12-03)

/// Total CPU of the Super+X panel's second open with a keyboard on the seat.
const SUPER_X_REOPEN_CPU_MAX: Duration = Duration::from_millis(29); // median 14.2 ms of three runs on pc-simu (2026-12-02), twice it or +20 ms: catches a doubling, not noise; 25.1 ms on the X230t (2026-12-03)

/// Total CPU of the daemon over one wallpaper change.
const WALLPAPER_CHANGE_CPU_MAX: Duration = Duration::from_millis(21); // median 0.6 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 1.5 ms on the X230t (2026-12-03)

/// The Super+X panel (`--tools`) with every built-in, 40 user entries and 16 states, opened to its
/// "launcher shown on" line. The states are read on a thread after the open and logged when done:
/// the settle outlasts them, and the count of that line is read once after the stop. Closed after.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn super_x_panel_open_cpu() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cpu-tools");
    let (sway, d) = common::drive::tools_mem_start("cpu-tools", &bus);
    std::thread::sleep(Duration::from_secs(2));

    let sampler = common::cpu::Sampler::start(d.pid());
    let t0 = Instant::now();
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    let wait = d.wait_for_since("launcher shown on", t0, DELAY);
    assert!(wait.is_some(), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(700));
    let g = sampler.stop();
    assert_eq!(d.count("tools: states read ("), 1, "the states were not read within the window: {:?}", d.log());
    report("Super+X panel open", &g, wait);
    check("Super+X panel open", &g, SUPER_X_OPEN_CPU_MAX);

    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for("launcher closed (toggle)", DELAY), "{:?}", d.log());
}

/// The Super+X panel opened a second time on a seat that has a keyboard (a virtual one, held by the
/// test): the first open binds the keyboard and SCTK parses the locale's Compose table, the close
/// keeps the keyboard, the second open parses nothing. The second open is the gesture measured.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn super_x_panel_reopen_cpu() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("cpu-tools-reopen");
    let (sway, d) = common::drive::tools_mem_start("cpu-tools-reopen", &bus);
    let _keyboard = sway.keyboard();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", 1, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher closed (toggle)", 1, DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(1));

    let sampler = common::cpu::Sampler::start(d.pid());
    let t0 = Instant::now();
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher shown on", 2, DELAY), "{:?}", d.log());
    let wait = Some(t0.elapsed());
    std::thread::sleep(Duration::from_millis(700));
    let g = sampler.stop();
    assert_eq!(d.count("tools: states read ("), 2, "the states were not read again within the window: {:?}", d.log());
    report("Super+X panel reopen", &g, wait);
    check("Super+X panel reopen", &g, SUPER_X_REOPEN_CPU_MAX);

    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count("launcher closed (toggle)", 2, DELAY), "{:?}", d.log());
}

/// One `--wallpaper next` with a fake setter (never a real one, burning some CPU before it sleeps) running from the start: the old
/// setter ended by its handle and reaped, the new one spawned, the name saved. The daemon's
/// threads are sampled; the replaced setter's own ticks are the daemon's `cutime + cstime`
/// (`children_ticks`), read before and after. The wait is the new setter's script having run.
#[test]
#[ignore = "headless sway (nix develop)"]
fn wallpaper_change_cpu() {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start("cpu-wallpaper", 1);
    let toml = wallpaper_burning_setup(&sway, Some("a.png"));
    let d = common::start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some("modules = [\"workspaces\", \"window\", \"clock\"]\n"),
            launcher_toml: Some(&toml),
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    assert!(d.wait_for("wallpaper: applied", DELAY), "the remembered wallpaper was not applied: {:?}", d.log());
    std::thread::sleep(Duration::from_secs(3));
    let old = setter_pids(&sway);
    assert_eq!(old.len(), 1, "one setter started at start: {:?}", d.log());
    let stat = || std::fs::read_to_string(format!("/proc/{}/stat", d.pid())).expect("the daemon's own stat");
    let children_before = common::cpu::children_ticks(&stat());

    let sampler = common::cpu::Sampler::start(d.pid());
    let t0 = Instant::now();
    assert_eq!(launcher(&sway, &Request::Wallpaper(WallpaperVerb::Next)), Reply::Done, "{:?}", d.log());
    let wait = loop {
        if setter_pids(&sway).len() >= 2 {
            break Some(t0.elapsed());
        }
        if t0.elapsed() > DELAY {
            break None;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    assert!(wait.is_some(), "the new setter never ran: {:?}", d.log());
    std::thread::sleep(Duration::from_millis(500));
    let g = sampler.stop();
    let after = stat();
    let children = common::cpu::children_ticks(&after).checked_sub(children_before).expect("cutime and cstime never go down");
    // The setter burns CPU before it sleeps, so its reaping inside the window adds at least a tick
    // (a 0 here means the probe reads the wrong fields, or the setter was not reaped).
    assert!(children >= 1, "the replaced setter's CPU never reached the daemon's children ticks: {children}");
    // One read after the stop: the old setter is gone (ended and reaped inside the window), the new one runs.
    assert_eq!(d.count("wallpaper: applied"), 2, "{:?}", d.log());
    assert!(!setter_alive(old[0]), "the replaced setter still runs: {:?}", d.log());
    let pids = setter_pids(&sway);
    assert!(pids.len() == 2 && setter_alive(pids[1]), "the new setter runs: {pids:?}");
    report("wallpaper change", &g, wait);
    eprintln!("cpu wallpaper change: replaced setter {children} ticks (children of the daemon)");
    check("wallpaper change", &g, WALLPAPER_CHANGE_CPU_MAX);
}
