//! The CPU probe's own tests (`common/cpu.rs`): burst arithmetic, the schedstat sum against a fake
//! `/proc`, and the sampler against this process. Not ignored: no sway, no daemon.

mod common;
use common::cpu::{Sampler, children_ticks, longest_burst, runtime_ns_under};
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn longest_burst_of_a_steady_spin() {
    // 10 samples 5 ms apart, the thread on CPU the whole time: one 45 ms burst.
    let s: Vec<_> = (0..10u64).map(|i| (ms(5 * i), 5_000_000 * i)).collect();
    assert_eq!(longest_burst(&s), ms(45));
}

#[test]
fn longest_burst_keeps_the_longest_of_two() {
    // 10 ms busy, 20 ms idle, 25 ms busy: 25 ms.
    let mut s = vec![(ms(0), 0u64)];
    let mut run = 0u64;
    for (t, busy) in [
        (5, true),
        (10, true),
        (15, false),
        (20, false),
        (25, false),
        (30, false),
        (35, true),
        (40, true),
        (45, true),
        (50, true),
        (55, true),
    ] {
        if busy {
            run += 5_000_000;
        }
        s.push((ms(t), run));
    }
    assert_eq!(longest_burst(&s), ms(25));
}

#[test]
fn longest_burst_ignores_idle_wall_time() {
    // 30 ms of wall time, 1 ms of run time: never busy.
    assert_eq!(longest_burst(&[(ms(0), 0), (ms(30), 1_000_000)]), Duration::ZERO);
}

#[test]
fn longest_burst_of_nothing_is_zero() {
    assert_eq!(longest_burst(&[]), Duration::ZERO);
}

#[test]
fn runtime_sum_survives_a_thread_that_exits() {
    let root = std::env::temp_dir().join(format!("alpheus-cpu-probe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let task = root.join("77/task");
    std::fs::create_dir_all(task.join("1")).unwrap();
    std::fs::create_dir_all(task.join("2")).unwrap();
    std::fs::write(task.join("1/schedstat"), "7000 0 0\n").unwrap();
    // task 2 has no schedstat: it exited between the directory read and the file read.
    assert_eq!(runtime_ns_under(&root, 77), 7000);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn children_ticks_reads_fields_16_and_17() {
    let stat = "42 (a b) S 1 42 42 0 -1 0 0 0 0 0 10 20 3 4 20 0 1 0 0";
    assert_eq!(children_ticks(stat), 7);
}

#[test]
fn sampler_sees_a_spin_in_this_process() {
    let sampler = Sampler::start(std::process::id());
    let spin = std::thread::spawn(|| {
        let t = Instant::now();
        let mut x = 0u64;
        while t.elapsed() < ms(40) {
            x = std::hint::black_box(x.wrapping_add(1));
        }
    });
    spin.join().unwrap();
    let g = sampler.stop();
    assert!(g.burst >= ms(30), "burst {:?}", g.burst);
    assert!(g.cpu >= ms(35), "cpu {:?}", g.cpu);
}
