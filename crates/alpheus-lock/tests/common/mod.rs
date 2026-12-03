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
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

pub const DELAY: Duration = Duration::from_secs(10);

pub struct Locker {
    child: Child,
    log: Arc<Mutex<Vec<String>>>,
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
    let mut child = command.spawn().unwrap();
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = log.clone();
    let err = child.stderr.take().unwrap();
    thread::spawn(move || {
        for l in BufReader::new(err).lines().map_while(Result::ok) {
            sink.lock().unwrap().push(l);
        }
    });
    Locker { child, log }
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

    /// Voluntary context switches of every thread (world-readable even when hardened).
    pub fn wakeups(&self) -> u64 {
        thread_sum(self.pid(), |status, _| switches(status))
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

// The small helpers the first attempt's sway file carried (the shared one keeps what every test crate needs).
/// wtype against the headless compositor only (WAYLAND_DISPLAY = sway.wayland).
pub fn wtype(sway: &Sway, args: &[&str]) -> std::process::ExitStatus {
    wtype_spawn(sway, args).wait().expect("wtype not found: run these tests inside `nix develop`")
}

/// Like `wtype`, but does not wait: on headless sway (`WLR_LIBINPUT_NO_DEVICES=1`),
/// the seat's only keyboard capability is wtype's own virtual keyboard, gone the
/// moment its process exits — so a test that must do something (read PSS, for
/// instance) between typing and a later key, while keeping the launcher's keyboard
/// bound throughout, has to use one continuous wtype invocation (several `-s`
/// delays) and this spawn, never two separate `wtype` calls.
///
/// Returns a guard, not the raw `Child`: a test that panics (an assertion
/// between the spawn and the explicit `wait()`) must still not leave a
/// `wtype` process running against the headless compositor.
pub fn wtype_spawn(sway: &Sway, args: &[&str]) -> WtypeChild {
    let child = Command::new("wtype")
        .args(args)
        .env_clear()
        .env("PATH", env::var_os("PATH").unwrap_or_default())
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("wtype not found: run these tests inside `nix develop`");
    WtypeChild(Some(child))
}

/// A spawned `wtype` process: killed and waited on drop if never explicitly
/// `wait()`-ed, so a panic anywhere in a test using it never leaks the
/// process into the headless compositor.
pub struct WtypeChild(Option<Child>);

impl WtypeChild {
    pub fn wait(mut self) -> std::io::Result<std::process::ExitStatus> {
        self.0.take().unwrap().wait()
    }
}

impl Drop for WtypeChild {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Is `pid` alive? A zombie (waiting to be reaped) counts as dead.
pub fn process_alive(pid: i32) -> bool {
    match fs::read_to_string(format!("/proc/{pid}/stat")) {
        Err(_) => false,
        Ok(st) => st.rsplit_once(')').and_then(|(_, r)| r.trim_start().chars().next()) != Some('Z'),
    }
}

/// Voluntary context switches in a /proc status file: the thread blocked, then ran again (a
/// wake-up). Involuntary ones are preemptions under CPU load, noise for a wake-up budget.
pub fn switches(status: &str) -> u64 {
    status
        .lines()
        .filter(|l| l.starts_with("voluntary_ctxt_switches:"))
        .filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
        .sum()
}

/// CPU clock ticks (utime + stime) in a /proc stat line: what a busy spin burns while it makes no
/// voluntary switch (it never blocks), so no wake-up count ever sees it.
pub fn cpu_ticks(stat: &str) -> u64 {
    let Some((_, rest)) = stat.rsplit_once(')') else { return 0 };
    // After the command: the state is field 3, utime and stime fields 14 and 15.
    rest.split_whitespace().skip(11).take(2).filter_map(|v| v.parse::<u64>().ok()).sum()
}

/// CPU ticks a loop at rest may use over 5 s (the clock's tick is 10 ms on Linux): a spin uses
/// hundreds.
pub const REST_TICKS: u64 = 2;

/// The CPU ticks allowed at rest over `window`: `REST_TICKS` per 5 s, never less than that.
pub fn rest_ticks(window: Duration) -> u64 {
    (REST_TICKS * window.as_secs().div_ceil(5)).max(REST_TICKS)
}

/// Asserts that `ticks` of CPU over an at-rest `window` are no spin.
pub fn assert_no_spin(ticks: u64, window: Duration, what: &str) {
    let allowed = rest_ticks(window);
    assert!(ticks <= allowed, "{what}: {ticks} CPU ticks in {window:?} at rest (≤ {allowed}): the loop spins");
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
