//! The CPU suite's probe: run time of a process's threads from `/proc/<pid>/task/*/schedstat`
//! (first field, ns on CPU) and a sampler that finds the longest burst of one thread. Run time,
//! never wall time: a loaded machine descheduling the daemon is no burst.
//!
//! Copied to `crates/control/alpheus/tests/support/cpu.rs` (the control center's CPU test): change both together.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How many times slower the X230t's i5-3320M is than pc-simu's Ryzen 9 5900X on this suite, for
/// a burst. Measured 2026-12-03 on every gesture, three runs on the X230t against pc-simu's
/// medians: burst ratios 1.2 (start) to 4.7 (twenty notifications), median 2.2, so 3. Only the
/// Super+X panel's first open crosses a 16 ms frame there (`docs/measurements.md`, section CPU,
/// "X230t factor, every gesture").
pub const X230T_FACTOR: u32 = 3;

/// A spike: one 60 Hz frame (16 ms) on the X230t, as pc-simu sees it. Follows the factor.
pub const SPIKE: Duration = Duration::from_millis(16 / X230T_FACTOR as u64);

/// How often the sampler reads. A burst crossing a sample boundary splits in two, and each half
/// must still fill half an interval to count as busy: the interval stays under `SPIKE / 4`, so
/// a burst just over `SPIKE` is always seen whole (and a loaded machine stretching a sleep by
/// a few ms does not hide it).
pub const SAMPLE_EVERY: Duration = Duration::from_millis(1);

/// Run time, in ns, of every thread of `pid` summed. A thread that exited between the directory
/// listing and the read counts 0.
pub fn runtime_ns(pid: u32) -> u64 {
    runtime_ns_under(Path::new("/proc"), pid)
}

/// `runtime_ns` against another root than `/proc` (the unit tests' fake one).
pub fn runtime_ns_under(proc_root: &Path, pid: u32) -> u64 {
    threads_runtime_under(proc_root, pid).into_iter().map(|(_, ns)| ns).sum()
}

/// (TID, run time ns) of each thread that could be read.
fn threads_runtime_under(proc_root: &Path, pid: u32) -> Vec<(u32, u64)> {
    let Ok(dir) = std::fs::read_dir(proc_root.join(pid.to_string()).join("task")) else { return Vec::new() };
    dir.flatten()
        .filter_map(|e| {
            let tid = e.file_name().to_str()?.parse::<u32>().ok()?;
            let text = std::fs::read_to_string(e.path().join("schedstat")).ok()?;
            Some((tid, text.split_whitespace().next()?.parse::<u64>().ok()?))
        })
        .collect()
}

/// The longest burst of one thread. `samples`: (elapsed, cumulative run time ns). An interval is
/// busy when the run time grew by at least half the wall time between its two samples; a burst is
/// a maximal run of busy intervals, its length the run time accumulated over them.
pub fn longest_burst(samples: &[(Duration, u64)]) -> Duration {
    let mut longest = 0u64;
    let mut current = 0u64;
    for w in samples.windows(2) {
        let wall = w[1].0.saturating_sub(w[0].0).as_nanos() as u64;
        let run = w[1].1.saturating_sub(w[0].1);
        if wall > 0 && run * 2 >= wall {
            current += run;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    Duration::from_nanos(longest)
}

/// What one gesture cost.
#[derive(Debug, Clone, Copy)]
pub struct Gesture {
    /// Run time of every thread of the process over the gesture.
    pub cpu: Duration,
    /// The longest burst of any one thread.
    pub burst: Duration,
    /// Threads seen at least once.
    pub threads: usize,
}

/// A test thread reading every thread's schedstat every `SAMPLE_EVERY`, from `start` to `stop`.
pub struct Sampler {
    pid: u32,
    stop: Arc<AtomicBool>,
    handle: JoinHandle<(Series, Names)>,
    base_zero: bool,
}

/// Per thread: (elapsed, cumulative run time ns) samples.
pub type Series = HashMap<u32, Vec<(Duration, u64)>>;

/// Per thread: its `comm` (name, 15 characters at most).
pub type Names = HashMap<u32, String>;

impl Sampler {
    /// Samples a process that has been running for a while: each thread's run time at its first
    /// read is its base (what it did before the gesture is not the gesture's).
    pub fn start(pid: u32) -> Sampler {
        perf_gate(pid, "before");
        Sampler::spawn(pid)
    }

    /// Samples a process just spawned: every thread's base is 0, so exec, the dynamic linker and
    /// the start of `main` before the first read count.
    pub fn start_at_spawn(pid: u32) -> Sampler {
        perf_gate(pid, "before");
        let mut s = Sampler::spawn(pid);
        s.base_zero = true;
        s
    }

    fn spawn(pid: u32) -> Sampler {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            let t0 = Instant::now();
            let mut series = Series::new();
            let mut names = Names::new();
            loop {
                let done = flag.load(Ordering::Relaxed);
                let at = t0.elapsed();
                for (tid, ns) in threads_runtime_under(Path::new("/proc"), pid) {
                    series.entry(tid).or_default().push((at, ns));
                    if needs_name(tid, pid, &names) {
                        let comm = std::fs::read_to_string(format!("/proc/{pid}/task/{tid}/comm")).unwrap_or_default();
                        names.insert(tid, comm.trim_end().to_string());
                    }
                }
                if done {
                    break;
                }
                std::thread::sleep(SAMPLE_EVERY);
            }
            (series, names)
        });
        Sampler { pid, stop, handle, base_zero: false }
    }

    pub fn stop(self) -> Gesture {
        self.stop_by_thread().0
    }

    /// `stop`, and what each thread name cost (the burst of one `alpheus-wallpap` thread, apart from the loop's).
    pub fn stop_by_thread(self) -> (Gesture, Vec<ThreadCost>) {
        self.stop.store(true, Ordering::Relaxed);
        let (series, mut names) = self.handle.join().expect("the sampler thread");
        names.insert(self.pid, LOOP.to_string());
        let g = gesture_of(&series, self.base_zero);
        let by_name = threads_of(&series, &names, self.base_zero);
        perf_gate(self.pid, "after");
        (g, by_name)
    }
}

/// Profiling hook, test-only (`CPU_PERF=1`, nothing otherwise): prints the PID and blocks until the
/// file `$TMPDIR/cpu-perf-<when>-<pid>` exists (polled every 50 ms; over ssh a `touch` from a second
/// shell is all it takes, stdin is not usable under cargo test). `before` is the point where
/// `perf record -p <pid>` is attached, `after` where it is stopped (Ctrl-C), the daemon still alive.
/// For a start, point `ALPHEUS_DEMON_UNDER_TEST` at a script that waits for the same `before` file
/// (`$$` is its PID, kept by `exec`) and then `exec`s the real daemon: perf, attached while the
/// script waits, follows the exec, so the whole start is recorded.
///
/// Never gated on the test process itself (the unit test of the sampler samples its own PID, and
/// nobody would be there to `touch` the file).
fn perf_gate(pid: u32, when: &str) {
    if !perf_gate_wanted(pid, std::env::var_os("CPU_PERF").as_deref()) {
        return;
    }
    let file = std::env::temp_dir().join(format!("cpu-perf-{when}-{pid}"));
    eprintln!("cpu-perf: daemon pid {pid}, {when}: touch {}", file.display());
    while !file.exists() {
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = std::fs::remove_file(&file);
}

/// Whether `perf_gate` waits: `CPU_PERF=1` and a PID that is not this process's.
pub fn perf_gate_wanted(pid: u32, cpu_perf: Option<&std::ffi::OsStr>) -> bool {
    cpu_perf.is_some_and(|v| v == "1") && pid != std::process::id()
}

/// The gesture a set of series makes. The total sums each thread's own growth, so a thread that
/// exits during the gesture keeps its run time up to its last sample (a process-wide sum would
/// lose all of it). A thread first seen after the first round was born during the gesture: it
/// counts from 0. With `base_zero` (a process just spawned) every thread counts from 0.
pub fn gesture_of(series: &Series, base_zero: bool) -> Gesture {
    let first_round = series.values().filter_map(|s| s.first().map(|f| f.0)).min();
    let cpu_ns: u64 = series
        .values()
        .map(|s| {
            let born_before = s.first().map(|f| f.0) == first_round;
            let base = if born_before && !base_zero { s[0].1 } else { 0 };
            s[s.len() - 1].1.saturating_sub(base)
        })
        .sum();
    let burst = series.values().map(|s| longest_burst(s)).max().unwrap_or_default();
    Gesture { cpu: Duration::from_nanos(cpu_ns), burst, threads: series.len() }
}

/// Whether the sampler reads `tid`'s comm again: never read, or a thread other than the main one
/// (`tid` == `pid`) still carrying the main thread's name. A thread started through
/// `Builder::name` has its parent's comm until it renames itself after the clone, so a sample in
/// that gap must not settle its name.
pub fn needs_name(tid: u32, pid: u32, names: &Names) -> bool {
    match names.get(&tid) {
        None => true,
        Some(name) => tid != pid && names.get(&pid) == Some(name),
    }
}

/// The name `stop_by_thread` gives the process's main thread (`tid == pid`, the event loop): the
/// other threads that inherited its comm are told apart from it.
pub const LOOP: &str = "loop thread";

/// What the threads of one name cost over a gesture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadCost {
    pub name: String,
    /// The longest burst of any one of them.
    pub burst: Duration,
    /// Their run time summed, on the rules of `gesture_of`.
    pub cpu: Duration,
}

/// `series` grouped by thread name (`names`; a thread never named counts under ""): each group's
/// longest single-thread burst and summed run time.
pub fn threads_of(series: &Series, names: &Names, base_zero: bool) -> Vec<ThreadCost> {
    let first_round = series.values().filter_map(|s| s.first().map(|f| f.0)).min();
    let mut out: Vec<ThreadCost> = Vec::new();
    for (tid, s) in series {
        let name = names.get(tid).map_or("", String::as_str);
        let base = if s.first().map(|f| f.0) == first_round && !base_zero { s[0].1 } else { 0 };
        let cpu = Duration::from_nanos(s[s.len() - 1].1.saturating_sub(base));
        let burst = longest_burst(s);
        match out.iter_mut().find(|t| t.name == name) {
            Some(t) => {
                t.burst = t.burst.max(burst);
                t.cpu += cpu;
            }
            None => out.push(ThreadCost { name: name.to_string(), burst, cpu }),
        }
    }
    out
}
