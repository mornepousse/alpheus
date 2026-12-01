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
    // 2026-12-01, pc-simu release: 7.9, 8.6 and 8.5 ms over three runs (the limit is 4 ms).
    ("startup, 3 outputs", Duration::from_micros(8_600)),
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

/// The line every gesture prints (`grep '^cpu '`).
fn report(what: &str, g: &Gesture) {
    eprintln!("cpu {what}: total {:.1} ms, burst {:.1} ms, threads {}", g.cpu.as_secs_f64() * 1e3, g.burst.as_secs_f64() * 1e3, g.threads);
}

/// The burst a gesture may have: `SPIKE`, or its recorded burst + 20 % when it is a known spike.
fn burst_ceiling(what: &str) -> Duration {
    KNOWN_SPIKES.iter().find(|(name, _)| *name == what).map_or(SPIKE, |(_, known)| known.mul_f64(1.2))
}

fn check(what: &str, g: &Gesture, total_max: Duration) {
    const RERUN: &str = "rerun it alone three times with --exact: only a failure that repeats is a regression";
    assert!(g.cpu <= total_max, "{what}: {:?} of CPU, over its budget of {total_max:?} ({RERUN})", g.cpu);
    let ceiling = burst_ceiling(what);
    assert!(g.burst <= ceiling, "{what}: a burst of {:?}, over {ceiling:?} ({RERUN})", g.burst);
}

#[test]
fn burst_ceiling_is_the_spike_unless_recorded() {
    assert_eq!(burst_ceiling("nothing known"), SPIKE);
    for (name, known) in KNOWN_SPIKES {
        assert!(*known > SPIKE, "{name} is listed but under the limit: take it off the list");
        assert!(burst_ceiling(name) > *known);
    }
}

#[path = "cpu/startup_theme.rs"]
mod startup_theme;
