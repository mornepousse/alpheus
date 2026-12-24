//! The soak (harness §5): one daemon in the isolated harness, 3 warm-up cycles then 30 cycles of
//! churn, and its fds, threads, children and anonymous memory sampled from `/proc/<its pid>`
//! only. A cycle: the launcher opened, typed in and closed; a popup per module; a burst of
//! notifications; an OSD pill; the quick panel opened and closed; a capture selector opened and
//! closed; an output plugged and unplugged (`drive::plug_unplug`); the theme reloaded. Bounds are
//! tolerant: the post-warm-up maximum plus 4 fds and 1 thread, no child at rest beyond the
//! warm-up's (the harness's fake `pw-dump` is the daemon's one resident child), and anonymous
//! memory by the leak-bound slope (the second half of the cycles keeps less than `ANON_HALF_KB`).
//! Bound recorded on B0 (pc-simu, 2026-12-22): fds 25, threads 5, children 1 at every rest; anonymous
//! memory 1368 KB after the warm-up, about 1440 KB after 15 cycles and 1448 KB after 30 (flat).
//! Left out: the tray item (a watcher's private-bus round trip per cycle; the tray suite churns it)
//! and the vanishing bus service (the private-bus suites do it).
//! `nice -n 19 cargo test -q --release -p alpheus-daemon --test soak -- --ignored --test-threads=1`.

mod common;

use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_common::launcher_ipc::verbs::osd::OsdVerb;
use alpheus_common::launcher_ipc::verbs::popup::PopupVerb;
use alpheus_common::launcher_ipc::verbs::quick::QuickVerb;
use common::displays::outputs_snapshot;
use common::*;
use std::time::Duration;

const DELAY: Duration = Duration::from_secs(10);
const WARM_UP: usize = 3;
const CYCLES: usize = 30;
/// Over the post-warm-up maximum (harness §5).
const FD_ALLOWANCE: usize = 4;
const THREAD_ALLOWANCE: usize = 1;
/// What the last 15 cycles may add to anonymous memory over the first 15 (KB): levelled off.
const ANON_HALF_KB: u64 = 256;
const GAP: Duration = Duration::from_millis(350);

const POPUPS: [PopupVerb; 2] = [PopupVerb::Clock, PopupVerb::Volume];

fn bar(backlight: &std::path::Path) -> String {
    format!(
        "modules = [\"launcher\", \"workspaces\", \"window\", \"volume\", \"network\", \"quick\", \"osd\", \"notifications\", \"displays\", \"clock\"]\n\
         [osd]\ntimeout_ms = 600\nbacklight_dir = {:?}\n",
        backlight.display().to_string()
    )
}

/// What the soak reads of the daemon, its own pid only.
#[derive(Debug, Clone, Copy)]
struct Sample {
    fds: usize,
    threads: usize,
    children: usize,
    anon_kb: u64,
}

fn sample(d: &Daemon) -> Sample {
    let pid = d.pid();
    let fds = std::fs::read_dir(format!("/proc/{pid}/fd")).map(|r| r.count()).unwrap_or(0);
    let tasks = std::fs::read_dir(format!("/proc/{pid}/task")).unwrap();
    let children = tasks
        .filter_map(Result::ok)
        .map(|t| std::fs::read_to_string(t.path().join("children")).unwrap_or_default().split_whitespace().count())
        .sum();
    Sample { fds, threads: d.threads(), children, anon_kb: d.anonymous_kb() }
}

fn ask(sway: &Sway, request: &Request) {
    assert_eq!(launcher(sway, request), Reply::Done, "{request:?}");
    std::thread::sleep(GAP);
}

/// The launcher opened, typed in and closed; `n` counts the opens.
fn launcher_cycle(sway: &Sway, d: &Daemon, n: usize) {
    ask(sway, &Request::Toggle);
    assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
    assert!(wtype(sway, &["-d", "20", "abc"]).success());
    ask(sway, &Request::Close);
    assert!(d.wait_for_count("launcher closed (", n, DELAY), "{:?}", d.log());
}

fn overlays(sway: &Sway) {
    for popup in POPUPS {
        ask(sway, &Request::Popup(popup));
        ask(sway, &Request::Popup(popup));
    }
    ask(sway, &Request::Osd(OsdVerb::Brightness));
    ask(sway, &Request::Quick(QuickVerb::Top));
    ask(sway, &Request::Quick(QuickVerb::Top));
    ask(sway, &Request::Capture(CaptureVerb::Area));
    assert!(wtype(sway, &["-k", "Escape"]).success());
    std::thread::sleep(GAP);
}

/// The theme file rewritten: the `n`th reload names one of two presets.
fn theme_reload(sway: &Sway, d: &Daemon, n: usize) {
    let theme = if n.is_multiple_of(2) { "gruvbox" } else { "tokyo-night" };
    write_atomically(&sway.runtime.join("config/alpheus"), "theme.toml", &format!("theme = \"{theme}\"\nmode = \"dark\"\n"));
    assert!(d.wait_for_count(&format!("theme reloaded: {theme}, dark"), n.div_ceil(2), DELAY), "{:?}", d.log());
}

/// One cycle of churn; `n` from 1.
fn cycle(sway: &Sway, d: &Daemon, peer: &Peer, first: &str, n: usize) {
    launcher_cycle(sway, d, n);
    overlays(sway);
    for k in 0..5 {
        drive::notify(peer, "Soak", &format!("Fictional notice {k}"), 1, 2000);
    }
    plug_and_theme(sway, d, first, n);
}

fn plug_and_theme(sway: &Sway, d: &Daemon, first: &str, n: usize) {
    drive::plug_unplug(sway, d, first, n);
    theme_reload(sway, d, n);
    std::thread::sleep(Duration::from_secs(1));
}

/// Waits for the rest after a cycle: notifications expired, pills gone, children reaped.
fn at_rest(d: &Daemon) -> Sample {
    std::thread::sleep(Duration::from_secs(3));
    sample(d)
}

/// The growth faults of `after` over the post-warm-up maximum.
fn faults(max: Sample, after: &[Sample]) -> Vec<String> {
    let mut out = Vec::new();
    for (k, s) in after.iter().enumerate() {
        if s.fds > max.fds + FD_ALLOWANCE {
            out.push(format!("cycle {}: {} fds, warm-up max {} + {FD_ALLOWANCE}", k + 1, s.fds, max.fds));
        }
        if s.threads > max.threads + THREAD_ALLOWANCE {
            out.push(format!("cycle {}: {} threads, warm-up max {} + {THREAD_ALLOWANCE}", k + 1, s.threads, max.threads));
        }
        if s.children > max.children {
            out.push(format!("cycle {}: {} children at rest, warm-up max {}", k + 1, s.children, max.children));
        }
    }
    let (mid, last) = (after[CYCLES / 2 - 1].anon_kb, after[CYCLES - 1].anon_kb);
    if last > mid + ANON_HALF_KB {
        out.push(format!("anonymous memory {last} KB after {CYCLES} cycles, {mid} KB after {}: still growing", CYCLES / 2));
    }
    out
}

fn max_of(samples: &[Sample]) -> Sample {
    let mut m = samples[0];
    for s in samples {
        (m.fds, m.threads, m.children, m.anon_kb) =
            (m.fds.max(s.fds), m.threads.max(s.threads), m.children.max(s.children), m.anon_kb.max(s.anon_kb));
    }
    m
}

/// The soak's figures are a release build's.
fn release_only(debug_assertions: bool) {
    assert!(!debug_assertions, "the soak measures a release build: cargo test --release");
}

#[test]
#[ignore = "release, headless sway and dbus-daemon (nix develop); pc-simu, nice -n 19"]
fn churn_keeps_no_fd_thread_child_or_memory() {
    release_only(cfg!(debug_assertions));
    let (bus, session) = (PrivateBus::start("soak-system"), PrivateBus::start("soak-session"));
    let backlight = drive::fake_backlight("soak-backlight");
    let text = bar(&backlight.0);
    let (sway, _hypr, d) = drive::start("soak", 1, &bus, Some(&session), Some(&text), PwDump::Silent);
    drive::wait_for_the_notification_server(&session);
    let peer = Peer::connect(&session);
    let first = outputs_snapshot(&sway, &d, 1..=1).outputs[0].description.clone();
    let mut warm = Vec::new();
    for n in 1..=WARM_UP {
        cycle(&sway, &d, &peer, &first, n);
        warm.push(at_rest(&d));
    }
    let mut after = Vec::new();
    for n in WARM_UP + 1..=WARM_UP + CYCLES {
        cycle(&sway, &d, &peer, &first, n);
        after.push(at_rest(&d));
    }
    let max = max_of(&warm);
    eprintln!(
        "soak: warm-up max {max:?}; after: {after:?}; bound: fds <= {}, threads <= {}",
        max.fds + FD_ALLOWANCE,
        max.threads + THREAD_ALLOWANCE
    );
    assert_eq!(faults(max, &after), Vec::<String>::new());
}

#[test]
fn the_soak_bounds_bite() {
    let s = |fds, threads, children, anon_kb| Sample { fds, threads, children, anon_kb };
    let max = s(20, 8, 0, 10_000);
    let flat = vec![s(22, 8, 0, 10_000); CYCLES];
    assert!(faults(max, &flat).is_empty(), "within the allowance");
    let mut grown = flat.clone();
    grown[CYCLES - 1] = s(25, 10, 1, 10_000 + 257);
    assert_eq!(faults(max, &grown).len(), 4, "{:?}", faults(max, &grown));
}
