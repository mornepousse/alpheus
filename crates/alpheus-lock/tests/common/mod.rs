//! The lock's headless harness: the bar's disposable sway (shared file) and `alpheus-lock-fake`
//! started against it with a cleared environment. Never Mae's session: the locker gets this test's
//! sway socket by absolute path and a runtime directory under the test's temporary directory,
//! nothing else of the environment. Never the real PAM: only the fake binary is ever started.
#![allow(dead_code)]

#[path = "../../../alpheus-daemon/tests/common/sway.rs"]
mod sway;
pub use sway::*;

use alpheus_common::theme::Rgb;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

pub const DELAY: Duration = Duration::from_secs(10);

pub struct Locker {
    child: Child,
    log: Arc<Mutex<Vec<String>>>,
    /// Set by the reader thread at the end of the stream: an exit is only final once the log is read.
    drained: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct LockerOptions<'a> {
    /// Another runtime directory (so another lock file); sway's socket stays the same.
    pub runtime: Option<&'a Path>,
    /// `ALPHEUS_LOCK_FAKE_DUMPABLE`: the memory tests read its PSS.
    pub dumpable: bool,
    /// `ALPHEUS_LOCK_FAKE_DEADLINE_MS`: the fake locker's check deadline (production's is 30 s).
    pub deadline_ms: Option<u64>,
}

/// This build's fake locker, or `ALPHEUS_LOCK_UNDER_TEST` (another build's fake, to measure it on
/// the same harness). Always a fake: asserted.
pub fn locker_binary() -> PathBuf {
    let p =
        env::var_os("ALPHEUS_LOCK_UNDER_TEST").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_alpheus-lock-fake")));
    assert_eq!(p.file_name().and_then(|n| n.to_str()), Some("alpheus-lock-fake"), "only the fake locker is ever started by a test");
    p
}

pub fn start_locker(sway: &Sway) -> Locker {
    start_locker_with(sway, &LockerOptions::default())
}

pub fn start_locker_with(sway: &Sway, o: &LockerOptions) -> Locker {
    let socket = sway.runtime.join(&sway.wayland);
    assert!(
        socket.starts_with(env::temp_dir()) && socket.exists(),
        "the locker only talks to this test's headless sway: {}",
        socket.display()
    );
    let runtime = o.runtime.unwrap_or(&sway.runtime);
    assert!(runtime.starts_with(env::temp_dir()), "{}", runtime.display());
    let config = sway.runtime.join("config");
    fs::create_dir_all(config.join("alpheus")).unwrap();
    let mut command = Command::new(locker_binary());
    command
        .env_clear()
        .env("HOME", &sway.runtime)
        .env("XDG_RUNTIME_DIR", runtime)
        .env("XDG_CONFIG_HOME", &config)
        .env("WAYLAND_DISPLAY", &socket)
        .env("ALPHEUS_POLICES", env::var_os("ALPHEUS_POLICES").unwrap_or_default())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if let Some(ms) = o.deadline_ms {
        command.env("ALPHEUS_LOCK_FAKE_DEADLINE_MS", ms.to_string());
    }
    if o.dumpable {
        command.env("ALPHEUS_LOCK_FAKE_DUMPABLE", "1");
    }
    Locker::from_child(command.spawn().unwrap())
}

impl Locker {
    /// Wraps a child whose stderr is piped: a thread reads it line by line into the log.
    pub fn from_child(mut child: Child) -> Locker {
        let log = Arc::new(Mutex::new(Vec::new()));
        let drained = Arc::new(AtomicBool::new(false));
        let (sink, done) = (log.clone(), drained.clone());
        let err = child.stderr.take().unwrap();
        thread::spawn(move || {
            for l in BufReader::new(err).lines().map_while(Result::ok) {
                sink.lock().unwrap().push(l);
            }
            done.store(true, Ordering::Release);
        });
        Locker { child, log, drained }
    }
}

impl Locker {
    pub fn pid(&self) -> i32 {
        self.child.id() as i32
    }

    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    pub fn count(&self, pattern: &str) -> usize {
        self.log().iter().filter(|l| l.contains(pattern)).count()
    }

    pub fn wait_for(&self, pattern: &str, timeout: Duration) -> bool {
        self.wait_for_count(pattern, 1, timeout)
    }

    pub fn wait_for_count(&self, pattern: &str, n: usize, timeout: Duration) -> bool {
        let t = Instant::now();
        while t.elapsed() < timeout {
            if self.count(pattern) >= n {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// The exit code within `timeout`, else None (a signal's death is Some(None) folded to None).
    pub fn exit(&mut self, timeout: Duration) -> Option<i32> {
        let t = Instant::now();
        while t.elapsed() < timeout {
            if let Some(s) = self.child.try_wait().unwrap() {
                // The process is gone, its last lines may still sit in the pipe: wait for the
                // reader (bounded: a child it left behind can hold the pipe open).
                let t = Instant::now();
                while !self.drained.load(Ordering::Acquire) && t.elapsed() < Duration::from_secs(1) {
                    thread::sleep(Duration::from_millis(5));
                }
                return s.code();
            }
            thread::sleep(Duration::from_millis(20));
        }
        None
    }

    pub fn alive(&self) -> bool {
        process_alive(self.pid())
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// The authentication children's pids, from the start-up line.
    pub fn children(&self) -> Vec<i32> {
        let log = self.log();
        let Some(rest) = log.iter().find_map(|l| l.split_once("authentication children: ").map(|(_, r)| r.to_string())) else {
            return Vec::new();
        };
        rest.split_once("(pids ")
            .map(|(_, p)| p.trim_end_matches(')').split(", ").filter_map(|n| n.parse().ok()).collect())
            .unwrap_or_default()
    }

    /// PSS in KB: only with `dumpable` (a hardened locker's smaps are unreadable by design).
    pub fn pss_kb(&self) -> u64 {
        pss_kb(self.pid())
    }

    /// The authentication children that really are this locker's children: the only other PIDs a
    /// measure ever reads (a stale or garbled log line reads nothing).
    pub fn own_children(&self) -> Vec<i32> {
        let me = self.pid();
        self.children()
            .into_iter()
            .filter(|c| *c > 1 && parent_of(&fs::read_to_string(format!("/proc/{c}/stat")).unwrap_or_default()) == Some(me))
            .collect()
    }

    /// PSS in KB of the locker plus its authentication children (spec Acceptance 1).
    pub fn pss_total_kb(&self) -> u64 {
        self.pss_kb() + self.own_children().into_iter().map(pss_kb).sum::<u64>()
    }

    /// CPU time in ns of the locker's and its children's live threads (`schedstat` field 1). Assumes
    /// the locker is single-threaded (a thread that exits drops out of the sum, as does everything
    /// after the process's own exit).
    pub fn runtime_ns(&self) -> u64 {
        std::iter::once(self.pid()).chain(self.own_children()).map(runtime_ns_of).sum()
    }

    /// Voluntary context switches of every thread of the locker and of its children
    /// (world-readable even when hardened).
    pub fn wakeups(&self) -> u64 {
        std::iter::once(self.pid()).chain(self.own_children()).map(|p| thread_sum(p, |status, _| switches(status))).sum()
    }

    /// CPU ticks of every thread.
    pub fn cpu_ticks(&self) -> u64 {
        thread_sum(self.pid(), |_, stat| cpu_ticks(stat))
    }
}

impl Drop for Locker {
    fn drop(&mut self) {
        self.kill();
    }
}

pub fn pss_kb(pid: i32) -> u64 {
    let t =
        fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).expect("smaps_rollup: is the locker dumpable (LockerOptions::dumpable)?");
    t.lines().find_map(|l| l.strip_prefix("Pss:")).and_then(|v| v.split_whitespace().next()).and_then(|v| v.parse().ok()).unwrap()
}

fn runtime_ns_of(pid: i32) -> u64 {
    fs::read_dir(format!("/proc/{pid}/task"))
        .map(|d| {
            d.flatten()
                .filter_map(|t| fs::read_to_string(t.path().join("schedstat")).ok()?.split_whitespace().next()?.parse::<u64>().ok())
                .sum()
        })
        .unwrap_or(0)
}

fn thread_sum(pid: i32, f: impl Fn(&str, &str) -> u64) -> u64 {
    fs::read_dir(format!("/proc/{pid}/task"))
        .map(|d| {
            d.flatten()
                .map(|t| {
                    f(
                        &fs::read_to_string(t.path().join("status")).unwrap_or_default(),
                        &fs::read_to_string(t.path().join("stat")).unwrap_or_default(),
                    )
                })
                .sum()
        })
        .unwrap_or(0)
}

pub fn rgb(Rgb(r, g, b): Rgb) -> [u8; 3] {
    [r, g, b]
}

/// Pixels of exactly `colour` in a screenshot.
pub fn count(shot: &Ppm, colour: [u8; 3]) -> usize {
    (0..shot.height).flat_map(|y| (0..shot.width).map(move |x| (x, y))).filter(|&(x, y)| shot.at(x, y) == Some(colour)).count()
}

/// `text` then Return, in one wtype run on this sway only, 500 ms in (the locker binds the virtual
/// keyboard when it appears).
pub fn type_and_enter(sway: &Sway, text: &str) {
    assert!(wtype(sway, &["-s", "500", text, "-k", "Return"]).success());
}

pub fn wait_until(ok: impl Fn() -> bool, timeout: Duration) -> bool {
    let t = Instant::now();
    while t.elapsed() < timeout {
        if ok() {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    false
}

/// Waits until the clock is away from a minute's turn (the locker's one timer at rest).
pub fn away_from_the_minute() {
    while !(2..=50).contains(&alpheus_daemon::clock::LocalTime::now().0.second) {
        thread::sleep(Duration::from_millis(200));
    }
}

/// The parent PID in a /proc stat line (field 4, after the command in parentheses).
pub fn parent_of(stat: &str) -> Option<i32> {
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

/// SIGKILLs `pid`, a PID read from the locker's log, only while it is a live child of `parent` (the
/// locker's PID): a stale or garbled log line never makes the test signal an unrelated process. A
/// pid that is gone or has another parent panics, signalling nothing.
pub fn kill_child(parent: i32, pid: i32) {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    assert!(parent > 1 && pid > 1 && parent_of(&stat) == Some(parent), "refusing to kill a process that is not a live child of the locker");
    // SAFETY: kill(2) towards a PID just checked to be our locker's child.
    unsafe { libc::kill(pid, libc::SIGKILL) };
}
