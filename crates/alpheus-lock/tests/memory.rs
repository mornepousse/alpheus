//! The lock's memory and wake-ups, in release (spec § 5). The locker is started dumpable
//! (`ALPHEUS_LOCK_FAKE_DUMPABLE`, the fake binary only): a hardened one's smaps are unreadable by
//! design. The asserts are the spec's Acceptance 1, 2 and 4 (PSS, wake-ups, no growth).
//! `nix develop -c cargo test --release -p alpheus-lock --features fake-auth --test memory -- --ignored --test-threads=1 --nocapture`
#![cfg(feature = "fake-auth")]

mod common;

use common::*;
use std::time::Duration;

fn require_release() {
    if cfg!(debug_assertions) {
        panic!("run with --release: debug roughly doubles PSS");
    }
}

fn locked(name: &str, outputs: u32) -> (Sway, Locker) {
    let sway = Sway::start_logged(name, outputs);
    let l = start_locker_with(&sway, &LockerOptions { dumpable: true, ..Default::default() });
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    std::thread::sleep(Duration::from_secs(2));
    (sway, l)
}

#[test]
#[ignore = "headless sway, release (nix develop, --features fake-auth)"]
fn pss_locked_3_outputs_within_10_mb() {
    require_release();
    let (_sway, l) = locked("lock-pss-3", 3);
    let children: Vec<u64> = l.own_children().into_iter().map(pss_kb).collect();
    let total = l.pss_total_kb();
    println!("outputs 3: total {total} KB (locker {} KB, children {children:?} KB)", l.pss_kb());
    assert!(total <= 10 * 1024, "{total} KB over the 10 MB budget (spec Acceptance 1)");
}

#[test]
#[ignore = "headless sway, release (nix develop, --features fake-auth)"]
fn an_output_costs_its_content_only() {
    require_release();
    let one = {
        let (_sway, l) = locked("lock-delta-1", 1);
        l.pss_total_kb()
    };
    let three = {
        let (_sway, l) = locked("lock-delta-3", 3);
        l.pss_total_kb()
    };
    let per_output = three.saturating_sub(one) / 2;
    println!("PSS 1 output {one} KB, 3 outputs {three} KB, per output {per_output} KB");
    assert!(per_output <= 1024, "an output costs {per_output} KB, over 1 MB (spec Acceptance 1, scale 1)");
}

#[test]
#[ignore = "headless sway and wtype, release (nix develop, --features fake-auth)"]
fn twenty_wrong_attempts_do_not_grow() {
    require_release();
    let (sway, l) = locked("lock-attempts", 1);
    // Warm-up: the second shm buffer (one more per output when a repaint lands while the first is
    // still held by the compositor) appears at an unpredictable attempt, at most one per output;
    // a measure taken before it would read it as growth (seen once in three runs: +3.2 MB).
    for k in 0..10 {
        type_and_enter(&sway, &format!("plover-warm-{k}"));
        assert!(l.wait_for_count("authentication failed", k + 1, DELAY), "{:?}", l.log());
    }
    std::thread::sleep(Duration::from_secs(3));
    let before = l.pss_total_kb();
    for k in 1..=20 {
        type_and_enter(&sway, &format!("plover-wrong-{k}"));
        assert!(l.wait_for_count("authentication failed", 10 + k, DELAY), "{:?}", l.log());
    }
    std::thread::sleep(Duration::from_secs(3));
    let after = l.pss_total_kb();
    println!("20 attempts: {before} → {after} KB");
    assert!(after <= before + 256, "grew {} KB over 20 attempts", after.saturating_sub(before));
}

/// Locked and idle between two minute ticks: no wake-up and no CPU (spec Acceptance 2).
#[test]
#[ignore = "headless sway, release, 40 s (nix develop, --features fake-auth)"]
fn idle_between_minutes_it_never_wakes() {
    require_release();
    let (_sway, l) = locked("lock-idle", 1);
    // 40 s must not cross a minute's turn (the timer's one legitimate wake-up): start 3..=15 s in.
    while !(3..=15).contains(&alpheus_daemon::clock::LocalTime::now().0.second) {
        std::thread::sleep(Duration::from_millis(200));
    }
    let (w0, r0) = (l.wakeups(), l.runtime_ns());
    let t = std::time::Instant::now();
    std::thread::sleep(Duration::from_secs(40));
    let (w, r) = (l.wakeups() - w0, l.runtime_ns().saturating_sub(r0));
    println!("idle {:?}: {w} wake-ups, {r} ns of CPU", t.elapsed());
    assert_eq!(w, 0, "{w} wake-ups while idle");
    assert!(r < 500_000, "{r} ns of CPU in 40 s");
}

/// Wake-ups across two full minutes (honest figure for the README: the minute timer, plus the
/// buffer releases it triggers). Printed, not asserted beyond a loose bound.
#[test]
#[ignore = "headless sway, release, two minutes (nix develop, --features fake-auth)"]
fn wakeups_over_two_minutes() {
    require_release();
    let (_sway, l) = locked("lock-minutes", 1);
    let w0 = l.wakeups();
    std::thread::sleep(Duration::from_secs(120));
    let w = l.wakeups() - w0;
    println!("wake-ups over 120 s: {w}");
    // Measured 4: two minute ticks and their buffer releases. A 30 s timer would make about 8.
    assert!(w <= 5, "{w} wake-ups in two minutes");
}
