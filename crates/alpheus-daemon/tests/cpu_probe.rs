//! The CPU probe's own tests (`common/cpu.rs`): burst arithmetic, the schedstat sum against a fake
//! `/proc`, and the sampler against this process. Not ignored: no sway, no daemon.

mod common;
use common::cpu::{SAMPLE_EVERY, SPIKE, Sampler, Series, gesture_of, longest_burst, perf_gate_wanted, runtime_ns_under, threads_of};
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
    struct Root(std::path::PathBuf);
    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let root = std::env::temp_dir().join(format!("alpheus-cpu-probe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let _guard = Root(root.clone());
    let task = root.join("77/task");
    std::fs::create_dir_all(task.join("1")).unwrap();
    std::fs::create_dir_all(task.join("2")).unwrap();
    std::fs::write(task.join("1/schedstat"), "7000 0 0\n").unwrap();
    // thread 2 has no schedstat: it exited between the directory read and the file read.
    assert_eq!(runtime_ns_under(&root, 77), 7000);
}

#[test]
fn the_perf_gate_never_waits_on_the_test_process_itself() {
    let on = Some(std::ffi::OsStr::new("1"));
    assert!(perf_gate_wanted(std::process::id() + 1, on), "another PID waits under CPU_PERF=1");
    assert!(!perf_gate_wanted(std::process::id(), on), "this process would wait for a touch nobody makes");
    assert!(!perf_gate_wanted(std::process::id() + 1, None), "nothing without CPU_PERF");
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
    assert!(g.burst >= ms(20), "burst {:?}", g.burst);
    assert!(g.cpu >= ms(35), "cpu {:?}", g.cpu);
}

#[test]
fn a_burst_just_over_the_spike_straddling_samples_is_seen() {
    // SPIKE + 0.4 ms of run time, read every millisecond: the first interval is 0.7 ms busy, then
    // whole busy intervals, the last one partly busy (0.7 ms again, SPIKE being whole
    // milliseconds), each still over half. A burst of 4.4 ms read every 5 ms splits 2.4 + 2.4 and
    // reads 0 (the old resolution; the second series below).
    let us = |n: u64| Duration::from_micros(n);
    let total = SPIKE.as_micros() as u64 + 400;
    let (first, full) = (700u64, (total - 700) / 1000);
    let mut s = vec![(us(0), 0u64)];
    let mut run = first;
    s.push((us(1000), run * 1000));
    for i in 2..=full + 1 {
        run += 1000;
        s.push((us(1000 * i), run * 1000));
    }
    s.push((us(1000 * (full + 2)), total * 1000));
    s.push((us(1000 * (full + 3)), total * 1000));
    assert!(total - run < 1000 && total - run >= 500, "the last interval must be partly busy over half");
    assert!(longest_burst(&s) >= SPIKE, "{:?}", longest_burst(&s));
    let coarse = [(us(0), 0u64), (us(5000), 0), (us(10000), 2_400_000), (us(15000), 4_800_000), (us(20000), 4_800_000)];
    assert_eq!(longest_burst(&coarse), Duration::ZERO, "documents what a coarse interval loses");
}

#[test]
fn the_sampling_interval_is_a_quarter_of_the_spike_at_most() {
    assert!(SAMPLE_EVERY <= SPIKE / 4, "{SAMPLE_EVERY:?} against {SPIKE:?}");
}

fn series(threads: &[(u32, &[(u64, u64)])]) -> Series {
    threads.iter().map(|(tid, v)| (*tid, v.iter().map(|(t, ns)| (ms(*t), *ns)).collect())).collect()
}

#[test]
fn a_thread_that_disappears_keeps_its_run_time_to_its_last_sample() {
    // Thread 2 is gone after its second read; thread 1 lives on.
    let s = series(&[(1, &[(0, 100), (5, 200)]), (2, &[(0, 1000), (1, 1500)])]);
    assert_eq!(gesture_of(&s, false).cpu, Duration::from_nanos(100 + 500));
}

#[test]
fn a_thread_first_seen_late_counts_from_zero() {
    let s = series(&[(1, &[(0, 100), (12, 200)]), (3, &[(10, 3000), (11, 5000)])]);
    let g = gesture_of(&s, false);
    assert_eq!(g.cpu, Duration::from_nanos(100 + 5000));
    assert_eq!(g.threads, 2);
}

#[test]
fn a_just_spawned_process_counts_every_thread_from_zero() {
    let s = series(&[(1, &[(0, 100), (12, 200)])]);
    assert_eq!(gesture_of(&s, true).cpu, Duration::from_nanos(200));
    assert_eq!(gesture_of(&s, false).cpu, Duration::from_nanos(100));
}

/// What a thread had run before the gesture: the base `threads_of` must subtract.
const BASE_NS: u64 = 7_000_000;

/// Samples (ms, ns) of a thread busy from `from` to `to` ms, one sample per ms, 1 ms of run time each.
fn busy(from: u64, to: u64) -> Vec<(u64, u64)> {
    (from..=to).map(|t| (t, BASE_NS + (t - from) * 1_000_000)).collect()
}

#[test]
fn threads_are_grouped_by_name_with_their_own_burst_and_cpu() {
    // The loop thread busy 3 ms, a worker busy 20 ms, a second thread of the same name 5 ms.
    let (a, b, c) = (busy(0, 3), busy(0, 20), busy(30, 35));
    let s = series(&[(1, &a), (2, &b), (3, &c)]);
    let names = [(1, "loop"), (2, "worker"), (3, "worker")].into_iter().map(|(t, n)| (t, n.to_string())).collect();
    let mut by = threads_of(&s, &names, false);
    by.sort_by(|x, y| x.name.cmp(&y.name));
    assert_eq!(by.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["loop", "worker"]);
    assert_eq!((by[0].burst, by[0].cpu), (ms(3), ms(3)));
    // The first-round worker has its 7 ms base taken off (20); the late one was born during the gesture
    // and counts whole, base included (7 + 5): 32 ms. The longest burst is the first's.
    assert_eq!((by[1].burst, by[1].cpu), (ms(20), ms(32)));
}

#[test]
fn a_thread_keeps_looking_for_its_name_while_it_has_its_parents() {
    use common::cpu::needs_name;
    let mut names = common::cpu::Names::new();
    assert!(needs_name(1, 1, &names), "never seen");
    names.insert(1, "daemon".into());
    assert!(!needs_name(1, 1, &names), "the main thread's name is final");
    assert!(
        needs_name(2, 1, &{
            names.insert(2, "daemon".into());
            names.clone()
        }),
        "a child still named as its parent has not renamed itself yet"
    );
    names.insert(2, "alpheus-wallpap".into());
    assert!(!needs_name(2, 1, &names));
}

#[test]
fn poll_since_counts_from_the_trigger_not_from_the_call() {
    let t0 = Instant::now().checked_sub(ms(50)).unwrap();
    let mut calls = 0;
    let waited = common::poll_since(t0, ms(1_000), || {
        calls += 1;
        calls == 3
    })
    .expect("the third look succeeds");
    assert!(waited >= ms(50), "{waited:?}: measured from the call, not from t0");
    assert_eq!(calls, 3);
}

#[test]
fn poll_since_gives_up_after_the_timeout() {
    let t0 = Instant::now();
    assert_eq!(common::poll_since(t0, ms(20), || false), None);
    assert!(t0.elapsed() >= ms(20));
}
