//! The CPU suite's probe: run time of a process's threads from `/proc/<pid>/task/*/schedstat`
//! (first field, ns on CPU) and a sampler that finds the longest burst of one thread. Run time,
//! never wall time: a loaded machine descheduling the daemon is no burst.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How many times slower the X230t's i5-3320M is than pc-simu's Ryzen 9 5900X on one thread.
/// Provisional until the X230t is measured (spec "The X230t factor").
pub const X230T_FACTOR: u32 = 4;

/// A spike: one 60 Hz frame (16 ms) on the X230t, as pc-simu sees it. Provisional with the factor.
pub const SPIKE: Duration = Duration::from_millis(16 / X230T_FACTOR as u64);

const SAMPLE_EVERY: Duration = Duration::from_millis(5);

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

/// `cutime + cstime` (fields 16 and 17) of a `/proc/<pid>/stat` line, in clock ticks: the CPU of
/// the children already waited for.
pub fn children_ticks(stat: &str) -> u64 {
    let Some((_, rest)) = stat.rsplit_once(')') else { return 0 };
    // After the command: the state is field 3, so fields 16 and 17 are the 14th and 15th words.
    rest.split_whitespace().skip(13).take(2).filter_map(|v| v.parse::<u64>().ok()).sum()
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

/// A test thread reading every thread's schedstat every 5 ms, from `start` to `stop`.
pub struct Sampler {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<Series>,
}

/// Per thread: (elapsed, cumulative run time ns) samples.
type Series = HashMap<u32, Vec<(Duration, u64)>>;

impl Sampler {
    pub fn start(pid: u32) -> Sampler {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            let t0 = Instant::now();
            let mut series = Series::new();
            loop {
                let done = flag.load(Ordering::Relaxed);
                let at = t0.elapsed();
                for (tid, ns) in threads_runtime_under(Path::new("/proc"), pid) {
                    series.entry(tid).or_default().push((at, ns));
                }
                if done {
                    break;
                }
                std::thread::sleep(SAMPLE_EVERY);
            }
            series
        });
        Sampler { stop, handle }
    }

    /// The total sums each thread's own growth, so a thread that exits during the gesture keeps
    /// its run time up to its last sample (a process-wide sum would lose all of it). A thread
    /// first seen after the first round was born during the gesture: it counts from 0.
    pub fn stop(self) -> Gesture {
        self.stop.store(true, Ordering::Relaxed);
        let series = self.handle.join().expect("the sampler thread");
        let first_round = series.values().filter_map(|s| s.first().map(|f| f.0)).min();
        let cpu_ns: u64 = series
            .values()
            .map(|s| {
                let born_before = s.first().map(|f| f.0) == first_round;
                let base = if born_before { s[0].1 } else { 0 };
                s[s.len() - 1].1.saturating_sub(base)
            })
            .sum();
        let burst = series.values().map(|s| longest_burst(s)).max().unwrap_or_default();
        Gesture { cpu: Duration::from_nanos(cpu_ns), burst, threads: series.len() }
    }
}
