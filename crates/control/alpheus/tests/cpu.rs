//! CPU cost of the control center (`alpheus --managed <token>`, a part that is not resident): the
//! run time of its threads from spawn to its first full frame, then over one Tab walk, and the
//! longest burst of any one thread (`support/cpu.rs`, a copy of the daemon suite's probe). A burst
//! over `SPIKE` fails unless the gesture is in `KNOWN_SPIKES`; the total is a regression guard.
//!
//! The opener (pty, cleared environment, fakes) is a copy of `memory.rs`'s `Tui::start` reduced to
//! what this test uses; the fakes are `support/fakes.rs` itself. Everything the tabs call goes to
//! the fakes: no session tool, no bus. The children the tabs fork (the fakes) are not counted: the
//! figure is the control center's own threads, as in the daemon suite.
//!
//! **Release only**, heavy: run at `nice -n 19`, alone, under the memory suite's lock on pc-simu:
//! `nix develop -c cargo test -q --release -p alpheus --test cpu -- --include-ignored --test-threads=1`
//! A budget that fails once is rerun alone, three times, with `--exact`.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[path = "support/cpu.rs"]
mod cpu;
use cpu::{Gesture, SPIKE, Sampler};
#[path = "support/fakes.rs"]
mod fakes;
use fakes::fake_tools;

const COLUMNS: u16 = 120;
const ROWS: u16 = 36;
/// After a gesture, before the next: the Home tab's first refresh answered and drawn (outside any
/// measured window).
const SETTLE: Duration = Duration::from_millis(1500);
const FRAME_TIMEOUT: Duration = Duration::from_secs(5);

/// Budgets of the total CPU of each gesture.
const OPEN_MAX: Duration = Duration::from_millis(23); // median 2.3 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 4.3 ms on the X230t (2026-12-03)
const TAB_WALK_MAX: Duration = Duration::from_millis(27); // median 6.3 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 16.2 ms on the X230t (2026-12-03)

/// Gestures whose burst is over `SPIKE` today, with the burst measured: asserted against that
/// figure plus 20 % instead, so a known defect cannot grow while the hunt removes it.
const KNOWN_SPIKES: &[(&str, Duration)] = &[];

/// Refuses to measure on a debug build. Takes the flag so the decision stays testable.
fn require_release(debug_assertions: bool) {
    assert!(
        !debug_assertions,
        "run with --release: these CPU budgets are tuned for the release binary — \
         nix develop -c cargo test --release -p alpheus --test cpu -- --ignored --test-threads=1"
    );
}

#[test]
fn require_release_panics_only_on_a_debug_build() {
    require_release(false);
    let panicked = std::panic::catch_unwind(|| require_release(true)).is_err();
    assert!(panicked, "a debug build must refuse to run these budget tests");
}

/// The line every gesture prints (`grep '^cpu '`), the daemon suite's format; `wait` is what the
/// owner feels, from the trigger to the frame the test waits for.
fn report(what: &str, g: &Gesture, wait: Duration) {
    eprintln!(
        "cpu {what}: total {:.1} ms, burst {:.1} ms, threads {}, wait {:.1} ms",
        g.cpu.as_secs_f64() * 1e3,
        g.burst.as_secs_f64() * 1e3,
        g.threads,
        wait.as_secs_f64() * 1e3
    );
}

/// The burst a gesture may have: `SPIKE`, or its recorded burst + 20 % when it is a known spike.
fn burst_ceiling(what: &str) -> Duration {
    KNOWN_SPIKES.iter().find(|(name, _)| *name == what).map_or(SPIKE, |(_, known)| known.mul_f64(1.2))
}

fn check(what: &str, g: &Gesture, total_max: Duration) {
    const RERUN: &str = "rerun it alone three times with --exact: only a failure that repeats is a regression";
    // A sampler on the wrong process reads nothing, or one idle thread.
    assert!(
        g.threads >= 1 && g.cpu > Duration::ZERO,
        "{what}: nothing measured ({} threads, {:?}): is the PID the control center's?",
        g.threads,
        g.cpu
    );
    // Both limits are evaluated, so a big spike shows its burst message and not only the total's.
    let mut over = Vec::new();
    if g.cpu > total_max {
        over.push(format!("{what}: {:?} of CPU, over its budget of {total_max:?}", g.cpu));
    }
    let ceiling = burst_ceiling(what);
    if g.burst > ceiling {
        over.push(format!("{what}: a burst of {:?}, over {ceiling:?}", g.burst));
    }
    assert!(over.is_empty(), "{} ({RERUN})", over.join("; "));
}

#[test]
fn burst_ceiling_is_the_spike_unless_recorded() {
    assert_eq!(burst_ceiling("nothing known"), SPIKE);
    for (name, known) in KNOWN_SPIKES {
        assert!(*known > SPIKE, "{name} is listed but under the limit: take it off the list");
        assert!(burst_ceiling(name) > *known);
    }
}

/// The two halves of the "nothing measured" guard, one test each: either alone must refuse.
#[test]
#[should_panic(expected = "nothing measured")]
fn check_refuses_a_gesture_with_no_cpu() {
    check("no cpu", &Gesture { cpu: Duration::ZERO, burst: Duration::ZERO, threads: 1 }, Duration::MAX);
}

#[test]
#[should_panic(expected = "nothing measured")]
fn check_refuses_a_gesture_with_too_few_threads() {
    check("few threads", &Gesture { cpu: Duration::from_millis(1), burst: Duration::ZERO, threads: 0 }, Duration::MAX);
}

#[test]
fn check_accepts_a_gesture_that_measured_something() {
    check("something", &Gesture { cpu: Duration::from_millis(1), burst: Duration::ZERO, threads: 1 }, Duration::MAX);
}

#[test]
fn check_reports_the_total_and_the_burst_together() {
    let both = Gesture { cpu: Duration::from_millis(50), burst: Duration::from_millis(40), threads: 3 };
    let payload = std::panic::catch_unwind(|| check("both", &both, Duration::from_millis(10))).expect_err("over both limits");
    let message = payload.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains("of CPU, over its budget") && message.contains("a burst of"), "{message}");
}

/// A test's own temporary directory, removed on drop (even while a failed assert unwinds).
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("alpheus-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The control center in its pseudo-terminal: on drop, unless it was reaped, its whole session's
/// group is killed (it leads its own, `setsid` below) and reaped. Only this child, never a pattern.
struct Tui {
    pid: i32,
    master: File,
    output: Arc<Mutex<Vec<u8>>>,
    reaped: bool,
}

impl Tui {
    fn start(home: &Path) -> Tui {
        let bin = home.join("bin");
        fake_tools(&bin);
        let runtime = home.join("runtime");
        fs::create_dir_all(&runtime).unwrap();
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
        let size = libc::winsize { ws_row: ROWS, ws_col: COLUMNS, ws_xpixel: 0, ws_ypixel: 0 };
        let (mut master, mut slave) = (-1, -1);
        // SAFETY: openpty(3) writes two new descriptors into the two ints; the name buffer is null
        // (not asked for), the termios null (defaults), the winsize a valid struct read only.
        let r = unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null(), &size) };
        assert_eq!(r, 0, "openpty: {}", std::io::Error::last_os_error());
        // SAFETY: both descriptors were just opened by openpty and are owned here alone.
        let (master, slave) = unsafe { (File::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
        let no_bus = format!("unix:path={}", runtime.join("no-bus").display());
        let mut command = Command::new(env!("CARGO_BIN_EXE_alpheus"));
        // `--managed <token>`: the program as the daemon's window runs it (it serves the control socket
        // under the temporary runtime directory), so the figures are the managed window's.
        command
            .arg("--managed")
            .arg("1-1")
            .env_clear()
            .env("PATH", &bin)
            .env("HOME", home)
            .env("TERM", "xterm-256color")
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_STATE_HOME", home.join("state"))
            .env("XDG_CACHE_HOME", home.join("cache"))
            .env("DBUS_SESSION_BUS_ADDRESS", &no_bus)
            .env("DBUS_SYSTEM_BUS_ADDRESS", &no_bus)
            .current_dir(home)
            .stdin(Stdio::from(slave.try_clone().unwrap()))
            .stdout(Stdio::from(slave.try_clone().unwrap()))
            .stderr(Stdio::from(slave));
        // SAFETY: the closure runs in the child between fork and exec and makes only
        // async-signal-safe syscalls: setsid(2) (its own session and group, so the drop kills
        // only it), ioctl(2) TIOCSCTTY (the pty on its stdin becomes its controlling terminal, as
        // a terminal emulator does), prctl(2) PDEATHSIG (it dies if this test is killed).
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        #[expect(clippy::zombie_processes, reason = "reaped by pid: `wait` or the drop (waitpid)")]
        let child = command.spawn().expect("the alpheus binary");
        let pid = child.id() as i32;
        drop(command); // the slave's copies close here: only the child holds the pty open
        let output = Arc::new(Mutex::new(Vec::new()));
        // The pty must be drained, or the child blocks once its buffer is full. Ends on EIO when the
        // child has closed its side.
        let (mut reader, sink) = (master.try_clone().unwrap(), output.clone());
        std::thread::spawn(move || {
            let mut buf = [0u8; 16384];
            while let Ok(n @ 1..) = reader.read(&mut buf) {
                sink.lock().unwrap().extend_from_slice(&buf[..n]);
            }
        });
        Tui { pid, master, output, reaped: false }
    }

    fn keys(&mut self, bytes: &[u8]) {
        self.master.write_all(bytes).unwrap();
    }

    fn output_len(&self) -> usize {
        self.output.lock().unwrap().len()
    }

    /// Waits for the output to hold `needle` past byte `from`: the frame a gesture ends on. The
    /// poll is the test's own thread, not the control center's.
    fn wait_for(&self, from: usize, needle: &[u8]) {
        let t = Instant::now();
        while !self.output.lock().unwrap()[from..].windows(needle.len()).any(|w| w == needle) {
            assert!(t.elapsed() < FRAME_TIMEOUT, "the frame never came: {:?}", String::from_utf8_lossy(needle));
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

impl Drop for Tui {
    fn drop(&mut self) {
        if self.reaped {
            return;
        }
        // SAFETY: kill(2) on the group our child leads (setsid at spawn), not reaped yet so still
        // ours, never -1 nor 0; then waitpid(2) reaps it.
        unsafe {
            libc::kill(-self.pid, libc::SIGKILL);
            libc::waitpid(self.pid, std::ptr::null_mut(), 0);
        }
    }
}

/// Spawn to the first full frame: the alternate screen entered and the Home tab drawn (the
/// "Volume" row the memory test waits for), sampled from spawn with every base 0.
fn spawn_to_first_frame(home: &Path) -> (Tui, Gesture, Duration) {
    let t = Instant::now();
    let tui = Tui::start(home);
    let sampler = Sampler::start_at_spawn(tui.pid as u32);
    tui.wait_for(0, b"\x1b[?1049h");
    tui.wait_for(0, b"Volume");
    let wait = t.elapsed();
    (tui, sampler.stop(), wait)
}

#[test]
#[ignore = "release only, runs the real binary in a pty: cargo test --release -p alpheus --test cpu -- --ignored"]
fn the_control_center_tui_open_cpu() {
    require_release(cfg!(debug_assertions));
    let home = TempDir::new("cpu-tui");
    let (mut tui, open, wait) = spawn_to_first_frame(&home.0);
    report("control center open", &open, wait);
    check("control center open", &open, OPEN_MAX);

    // One Tab walk from Home to the last tab, Diag: each Tab is waited for until its frame is
    // out (the output grows), the last until the Diag tab's own heading is drawn (from the walk's
    // start mark: the heading is fixed text and may come before `systemctl` answers). The window
    // then settles, so the Diag tab's own refresh lands inside it.
    std::thread::sleep(SETTLE);
    let t = Instant::now();
    let start = tui.output_len();
    let sampler = Sampler::start(tui.pid as u32);
    for _ in 0..7 {
        let mark = tui.output_len();
        tui.keys(b"\t");
        tui.wait_for(mark, b"\x1b[");
    }
    tui.wait_for(start, b"FAILED UNITS");
    let wait = t.elapsed();
    std::thread::sleep(Duration::from_millis(500));
    let walk = sampler.stop();
    report("control center tab walk", &walk, wait);
    check("control center tab walk", &walk, TAB_WALK_MAX);

    // The end state, one read after the window: the Diag tab asked its tools, none fell through.
    let unexpected = fs::read_to_string(home.0.join("bin/unexpected")).unwrap_or_default();
    let calls = fs::read_to_string(home.0.join("bin/calls")).unwrap_or_default();
    assert!(calls.lines().any(|l| l == "systemctl"), "the Diag tab never asked systemctl within the window: {calls}");
    assert!(unexpected.is_empty(), "calls no fake answers (a backend's argv changed?): {unexpected}");
    tui.keys(b"q");
}

/// From the first frame to the Wi-Fi network the fake nmcli answers (`MON_WIFI_1`) on screen. The
/// fakes answer in a few milliseconds: past that, the loop sat on its wait with the answer already
/// in. A loop that draws a read only after its whole `TURN` takes about 100 ms here.
const SETTLE_MAX: Duration = Duration::from_millis(60);

#[test]
#[ignore = "release only, runs the real binary in a pty: cargo test --release -p alpheus --test cpu -- --ignored"]
fn the_home_tab_settles_soon_after_the_first_frame() {
    require_release(cfg!(debug_assertions));
    let home = TempDir::new("cpu-settle");
    let t = Instant::now();
    let tui = Tui::start(&home.0);
    tui.wait_for(0, b"Volume");
    let first = t.elapsed();
    tui.wait_for(0, b"MON_WIFI_1");
    let settle = t.elapsed().saturating_sub(first);
    eprintln!("control center settle: first frame {first:?}, network drawn {settle:?} later");
    assert!(settle < SETTLE_MAX, "the network came {settle:?} after the first frame (max {SETTLE_MAX:?})");
}
