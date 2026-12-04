use super::*;
use alpheus_common::launcher_ipc::{Reply, Request, WallpaperVerb};
use common::{Backend, launcher};
use std::time::Instant;

/// Total CPU of the Super+X panel opening (40 user entries, 16 states).
const SUPER_X_OPEN_CPU_MAX: Duration = Duration::from_millis(37); // median 16.8 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 34.6 ms on the X230t (2026-12-03)

/// Total CPU of the Super+X panel's second open with a keyboard on the seat.
const SUPER_X_REOPEN_CPU_MAX: Duration = Duration::from_millis(29); // median 14.2 ms of three runs on pc-simu (2026-12-02), twice it or +20 ms: catches a doubling, not noise; 25.1 ms on the X230t (2026-12-03)

/// Total CPU of the daemon over one 4K PNG set on a 1920 x 1080 output.
const WALLPAPER_PNG_CPU_MAX: Duration = Duration::from_millis(131); // median 65.2 ms of three runs on pc-simu (2026-12-04), twice it: catches a doubling, not noise; the loop thread 3.0-3.6 ms, the decode burst 58-61 ms on `alpheus-wallpap`

/// Total CPU of the daemon over one 4K JPEG set on a 1920 x 1080 output.
const WALLPAPER_JPEG_CPU_MAX: Duration = Duration::from_millis(80); // median 39.6 ms of three runs on pc-simu (2026-12-04), twice it: catches a doubling, not noise; the loop thread 3.2-3.3 ms, the decode burst 14-28 ms on `alpheus-wallpap`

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

/// One `--wallpaper next` on a 1920 x 1080 output, the daemon drawing the image itself: the decode
/// and the scaling run on the short-lived `alpheus-wallpap` thread (comm, 15 characters), the loop
/// thread only starts it and commits the result. The wait is the `wallpaper: applied` line.
fn wallpaper_set(name: &str, what: &str, file: &str, image: &[u8], total_max: Duration) {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start(name, 1);
    sway.command("output HEADLESS-1 mode --custom 1920x1080");
    let walls = sway.runtime.join("walls");
    std::fs::create_dir_all(&walls).unwrap();
    std::fs::write(walls.join(file), image).unwrap();
    let toml = format!("[wallpaper]\ndir = {:?}\n", walls.display().to_string());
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
    std::thread::sleep(Duration::from_secs(3));
    let loop_name = std::fs::read_to_string(format!("/proc/{}/comm", d.pid())).expect("the daemon's own comm").trim_end().to_string();

    let sampler = common::cpu::Sampler::start(d.pid());
    let t0 = Instant::now();
    assert_eq!(launcher(&sway, &Request::Wallpaper(WallpaperVerb::Next)), Reply::Done, "{:?}", d.log());
    let wait = d.wait_for_since("wallpaper: applied", t0, DELAY);
    assert!(wait.is_some(), "the wallpaper was not applied: {:?}", d.log());
    std::thread::sleep(Duration::from_millis(500));
    let (g, by) = sampler.stop_by_thread();
    report(what, &g, wait);
    for t in &by {
        eprintln!("cpu {what}: thread {:?}: cpu {:.1} ms, burst {:.1} ms", t.name, t.cpu.as_secs_f64() * 1e3, t.burst.as_secs_f64() * 1e3);
    }
    check_wallpaper(what, &g, &by, &loop_name, total_max);
}

/// The wallpaper gesture's limits: the loop thread (and every thread but the decode one) under
/// `SPIKE`, the decode burst on `alpheus-wallpap` and nowhere else, the total under its budget.
fn check_wallpaper(what: &str, g: &Gesture, by: &[common::cpu::ThreadCost], loop_name: &str, total_max: Duration) {
    const DECODE: &str = "alpheus-wallpap";
    let decode = by.iter().find(|t| t.name == DECODE).map(|t| t.burst);
    let loop_burst = by.iter().find(|t| t.name == loop_name).map(|t| t.burst);
    let mut over = Vec::new();
    match (decode, loop_burst) {
        (Some(d), Some(l)) => {
            if d <= SPIKE {
                over.push(format!("{what}: the decode burst is only {d:?}: it did not land on {DECODE}"));
            }
            if l > SPIKE {
                over.push(format!("{what}: the loop thread burst {l:?}, over {SPIKE:?}"));
            }
        }
        _ => over.push(format!("{what}: no {DECODE} or no {loop_name} thread sampled: {by:?}")),
    }
    for t in by.iter().filter(|t| t.name != DECODE && t.name != loop_name && t.burst > SPIKE) {
        over.push(format!("{what}: thread {:?} burst {:?}, over {SPIKE:?}", t.name, t.burst));
    }
    if g.cpu > total_max {
        over.push(format!("{what}: {:?} of CPU, over its budget of {total_max:?}", g.cpu));
    }
    assert!(over.is_empty(), "{} (rerun it alone three times with --exact: only a failure that repeats is a regression)", over.join("; "));
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn wallpaper_set_4k_png() {
    wallpaper_set("cpu-wall-png", "wallpaper set 4K PNG", "a.png", &common::images::png_4k(), WALLPAPER_PNG_CPU_MAX);
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn wallpaper_set_4k_jpeg() {
    wallpaper_set("cpu-wall-jpeg", "wallpaper set 4K JPEG", "a.jpg", &common::images::jpeg(3840, 2160, 2, false), WALLPAPER_JPEG_CPU_MAX);
}
