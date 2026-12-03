//! The lock's CPU and time to lock, printed with the field names of the hyprlock test of
//! `feat/cpu-spikes` (`hyprlock_lock_and_unlock`) so Task 10 compares them on the same harness.
//! Asserts only hyprlock's documented figures; the comparison itself is the audit's.
//! `nix develop -c cargo test --release -p alpheus-lock --features fake-auth --test acceptance -- --ignored --nocapture`
#![cfg(feature = "fake-auth")]

mod common;

use common::*;
use std::time::{Duration, Instant};

#[test]
#[ignore = "headless sway, release (nix develop, --features fake-auth)"]
fn lock_cpu_and_time() {
    if cfg!(debug_assertions) {
        panic!("run with --release");
    }
    let sway = Sway::start_logged("lock-acceptance", 1);
    let t0 = Instant::now();
    let l = start_locker_with(&sway, &LockerOptions { dumpable: true, ..Default::default() });
    let wait = loop {
        if l.count("session locked") > 0 {
            break t0.elapsed();
        }
        assert!(t0.elapsed() < DELAY, "never locked: {:?}", l.log());
        std::thread::sleep(Duration::from_millis(1));
    };
    let cpu_ns = l.runtime_ns();
    std::thread::sleep(Duration::from_secs(2));
    let pss = l.pss_total_kb();
    let (cpu_ms, wait_ms) = (cpu_ns as f64 / 1e6, wait.as_secs_f64() * 1e3);
    println!("lock-cpu-ms {cpu_ms:.1}\nlock-wait-ms {wait_ms:.0}\npss-kb {pss}");
    assert!(wait_ms < 2400.0, "lock-wait {wait_ms:.0} ms");
    assert!(cpu_ms < 400.0, "lock-cpu {cpu_ms:.1} ms");
}
