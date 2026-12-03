//! The lock's memory and wake-ups, in release (spec § 5). The locker is started dumpable
//! (`ALPHEUS_LOCK_FAKE_DUMPABLE`, the fake binary only): a hardened one's smaps are unreadable by
//! design. Figures go to the README; the asserts are no-growth and no-wake-up only (the spec sets
//! no PSS budget).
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
fn pss_locked_on_1_and_3_outputs() {
    require_release();
    for outputs in [1, 3] {
        let (_sway, l) = locked(&format!("lock-pss-{outputs}"), outputs);
        let children: Vec<u64> = l.children().iter().map(|p| pss_kb(*p)).collect();
        let pss = l.pss_kb();
        println!("outputs {outputs}: locker {pss} KB, children {children:?} KB");
        // Generous (measured 9.1 and 16.1 MB): only a regression, such as a buffer per frame, bites.
        let budget_kb = if outputs == 1 { 15 * 1024 } else { 30 * 1024 };
        assert!(pss < budget_kb, "{outputs} output(s): {pss} KB over the {budget_kb} KB budget");
    }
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
    let before = l.pss_kb();
    for k in 1..=20 {
        type_and_enter(&sway, &format!("plover-wrong-{k}"));
        assert!(l.wait_for_count("authentication failed", 10 + k, DELAY), "{:?}", l.log());
    }
    std::thread::sleep(Duration::from_secs(3));
    let after = l.pss_kb();
    println!("20 attempts: {before} → {after} KB");
    assert!(after <= before + 256, "grew {} KB over 20 attempts", after.saturating_sub(before));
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
