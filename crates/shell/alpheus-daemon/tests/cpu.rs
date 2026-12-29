//! CPU cost of the heavy gestures: the run time of the daemon's threads over one gesture, and the
//! longest burst of any one thread, from `/proc/<pid>/task/*/schedstat` (`common/cpu.rs`). A burst
//! over `SPIKE` (one 60 Hz frame on the X230t, as pc-simu sees it) fails; a gesture's total CPU is
//! a regression guard only.
//!
//! **Release only**, heavy: run at `nice -n 19`, alone, under the memory suite's lock on pc-simu:
//! `nix develop -c cargo test -q --release -p alpheus-daemon --test cpu -- --include-ignored --test-threads=1`
//!
//! A budget that fails once is rerun alone, three times, with `--exact` (e.g.
//! `--exact startup_theme::startup_cpu_on_three_outputs`); only a failure that repeats is a regression.

mod common;
use common::cpu::{Gesture, SPIKE};
use common::{DaemonOptions, FakeHyprland, PrivateBus, PwDump, SIGNATURE, Sway, spawn_daemon_with, write_atomically};
use std::time::Duration;

const DELAY: Duration = Duration::from_secs(10);

/// Gestures whose burst is over `SPIKE` today, with the burst measured: asserted against that
/// figure plus 20 % instead, so a known defect cannot grow while the hunt removes it.
const KNOWN_SPIKES: &[(&str, Duration)] = &[
    // The first open of a session grabs the keyboard for the first time: SCTK compiles the compositor's
    // xkb keymap and parses the locale's Compose table inside that bind (`App::keyboard_acquire`, 3.0 to
    // 3.4 ms of the burst on pc-simu, profile 2026-12-21), not cold glyph caches. Burst 15.1 ms on the
    // X230t (2026-12-03), 6.2-6.8 ms on pc-simu (2026-12-02); the reopen keeps the keyboard bound
    // (docs/decisions.md, "The launcher keeps its keyboard after a close") and sits at the line on
    // pc-simu (4.5-5.4 ms), under a frame on the X230t. Owner's decision, 2026-12-03: kept, once per
    // session and nothing visible; SCTK compiles inside its own event handler, so no invisible fix
    // lowers it without a keyboard bound at start (resident RAM and start work; audit
    // 2026-12-01-cpu-spikes, "the first open on the X230t").
    ("Super+X panel open", Duration::from_micros(6_800)),
];

/// Refuses to measure on a debug build (a debug binary is several times slower, so its bursts and
/// totals say nothing about the one that ships). Takes the flag so the decision stays testable.
fn require_release(debug_assertions: bool) {
    assert!(
        !debug_assertions,
        "run with --release: these CPU budgets are tuned for the release binary — \
         nix develop -c cargo test --release -p alpheus-daemon --test cpu -- --ignored --test-threads=1"
    );
}

#[test]
fn require_release_panics_only_on_a_debug_build() {
    require_release(false);
    let panicked = std::panic::catch_unwind(|| require_release(true)).is_err();
    assert!(panicked, "a debug build must refuse to run these budget tests");
}

/// The line every gesture prints (`grep '^cpu '`); `wait` is what the owner feels, from the
/// trigger to the line the test waits for, when the gesture has one.
fn report(what: &str, g: &Gesture, wait: Option<Duration>) {
    let wait = wait.map_or(String::new(), |w| format!(", wait {:.1} ms", w.as_secs_f64() * 1e3));
    eprintln!(
        "cpu {what}: total {:.1} ms, burst {:.1} ms, threads {}{wait}",
        g.cpu.as_secs_f64() * 1e3,
        g.burst.as_secs_f64() * 1e3,
        g.threads
    );
}

/// The burst a gesture may have: `SPIKE`, or its recorded burst + 20 % when it is a known spike.
fn burst_ceiling(what: &str) -> Duration {
    KNOWN_SPIKES.iter().find(|(name, _)| *name == what).map_or(SPIKE, |(_, known)| known.mul_f64(1.2))
}

fn check(what: &str, g: &Gesture, total_max: Duration) {
    check_threads(what, g, total_max, 2);
}

/// `check` for a process that may have one thread only (the `alpheus-launch` client).
fn check_threads(what: &str, g: &Gesture, total_max: Duration, min_threads: usize) {
    const RERUN: &str = "rerun it alone three times with --exact: only a failure that repeats is a regression";
    // A sampler on the wrong process (a wrapper in front of the daemon) reads one idle thread.
    assert!(
        g.threads >= min_threads && g.cpu > Duration::ZERO,
        "{what}: nothing measured ({} threads, {:?}): is the PID the daemon's?",
        g.threads,
        g.cpu
    );
    // Both limits are evaluated, so a big spike shows its burst message and not only the total's.
    let mut over = Vec::new();
    if g.cpu > total_max {
        over.push(format!("{what}: {:?} of CPU, over its budget of {total_max:?}", g.cpu));
    }
    let ceiling = burst_ceiling(what);
    if g.burst > ceiling {
        over.push(format!("{what}: a burst of {:?}, over {ceiling:?}", g.burst));
    }
    assert!(over.is_empty(), "{} ({RERUN})", over.join("; "));
}

#[test]
fn burst_ceiling_is_the_spike_unless_recorded() {
    assert_eq!(burst_ceiling("nothing known"), SPIKE);
    for (name, known) in KNOWN_SPIKES {
        assert!(*known > SPIKE, "{name} is listed but under the limit: take it off the list");
        assert!(burst_ceiling(name) > *known);
    }
}

/// The two halves of the "nothing measured" guard, one test each: either alone must refuse.
#[test]
#[should_panic(expected = "nothing measured")]
fn check_refuses_a_gesture_with_no_cpu() {
    check("no cpu", &Gesture { cpu: Duration::ZERO, burst: Duration::ZERO, threads: 3 }, Duration::MAX);
}

#[test]
#[should_panic(expected = "nothing measured")]
fn check_refuses_a_gesture_with_too_few_threads() {
    check("few threads", &Gesture { cpu: Duration::from_millis(1), burst: Duration::ZERO, threads: 1 }, Duration::MAX);
}

#[test]
fn check_accepts_a_gesture_that_measured_something() {
    check("something", &Gesture { cpu: Duration::from_millis(1), burst: Duration::ZERO, threads: 3 }, Duration::MAX);
}

#[test]
fn check_reports_the_total_and_the_burst_together() {
    let both = Gesture { cpu: Duration::from_millis(50), burst: Duration::from_millis(40), threads: 3 };
    let payload = std::panic::catch_unwind(|| check("both", &both, Duration::from_millis(10))).expect_err("over both limits");
    let message = payload.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains("of CPU, over its budget") && message.contains("a burst of"), "{message}");
}

#[path = "cpu/bar_damage.rs"]
mod bar_damage;
#[path = "cpu/displays.rs"]
mod displays;
#[path = "cpu/launcher.rs"]
mod launcher;
#[path = "cpu/notifications.rs"]
mod notifications;
#[path = "cpu/outside.rs"]
mod outside;
#[path = "cpu/quick.rs"]
mod quick;
#[path = "cpu/sound.rs"]
mod sound;
#[path = "cpu/startup_theme.rs"]
mod startup_theme;
#[path = "cpu/tools.rs"]
mod tools;
