//! The lock's CPU and time to lock, printed with the field names of hyprlock's documented figures
//! (the audit, docs/superpowers/audits/2026-12-03-lock-screen.md); no live hyprlock test exists.
//! Asserts only hyprlock's documented figures; the comparison itself is the audit's.
//! `nix develop -c cargo test --release -p alpheus-lock --features fake-auth --test acceptance -- --ignored --nocapture`
#![cfg(feature = "fake-auth")]

mod common;

use alpheus_lock::fake::FAKE_PASSWORD;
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
    let mut l = start_locker_with(&sway, &LockerOptions { dumpable: true, ..Default::default() });
    let wait = loop {
        if l.count("session locked") > 0 {
            break t0.elapsed();
        }
        assert!(t0.elapsed() < DELAY, "never locked: {:?}", l.log());
        std::thread::sleep(Duration::from_millis(1));
    };
    let cpu_ns = l.runtime_ns();
    let rest0 = l.runtime_ns();
    std::thread::sleep(Duration::from_secs(2));
    let rest_ns = l.runtime_ns().saturating_sub(rest0);
    let pss = l.pss_total_kb();
    // The unlock: the right password, then the exit. The CPU is the last reading before the process
    // is gone (polled each millisecond; there is no sampler, so no "burst").
    type_and_enter(&sway, FAKE_PASSWORD);
    let t1 = Instant::now();
    let mut last = l.runtime_ns();
    while l.exit(Duration::from_millis(1)).is_none() {
        assert!(t1.elapsed() < DELAY, "still locked: {:?}", l.log());
        last = l.runtime_ns().max(last);
    }
    let unlock_wait = t1.elapsed();
    let unlock_ns = last.saturating_sub(cpu_ns + rest_ns);
    let ms = |ns: u64| ns as f64 / 1e6;
    let (cpu_ms, wait_ms) = (ms(cpu_ns), wait.as_secs_f64() * 1e3);
    println!(
        "cpu alpheus-lock: lock {cpu_ms:.1} ms of CPU (no burst: no sampler) in {wait_ms:.0} ms, locked {:.1} ms of CPU per 2 s, PSS {pss} KB, unlock {:.1} ms of CPU in {:.0} ms",
        ms(rest_ns),
        ms(unlock_ns),
        unlock_wait.as_secs_f64() * 1e3
    );
    println!("lock-cpu-ms {cpu_ms:.1}\nlock-wait-ms {wait_ms:.0}\npss-kb {pss}");
    assert!(wait_ms < 2400.0, "lock-wait {wait_ms:.0} ms");
    assert!(cpu_ms < 400.0, "lock-cpu {cpu_ms:.1} ms");
}
