//! The control center's surface, memory and wake-ups (a part that is not resident): the real
//! `alpheus` (no TTY, so it execs `alpheus-surface`, same PID) on a disposable headless sway, its PSS
//! read at open, after one visit of every tab and after 20 more cycles, its loop's wake-ups counted
//! at rest next to the terminal version's, and nothing left after a close. The owner's rule
//! (docs/decisions.md "Every part is measured, resident or not").
//!
//! Nothing touches the session: the harness's temporary run directory, a cleared environment and a
//! PATH made of the fakes of `crates/alpheus/tests/support/fakes.rs` alone (they print anonymised
//! fixtures, record their calls and fail anything else, so no session tool runs).
//!
//! **Release only**, like the other memory suites: the programs ship in release, a debug build
//! inflates PSS. Build both programs first (the harness refuses stale ones), then:
//! `cargo build --release -p alpheus -p alpheus-surface && nice -n 19 cargo test -q --release -p
//! alpheus-daemon --test center_memory -- --include-ignored --test-threads=1`
//!
//! The bounds are first bounds: about twice the highest of the first three runs, rounded up to the
//! megabyte (docs/measurements.md "Parts that are not resident").

mod common;

#[path = "../../alpheus/tests/support/fakes.rs"]
mod fakes;

use common::{GroupChild, Sway, TempDir, center_binary, wtype};
use std::fs::{self, File};
use std::io::Read;
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// First bound of the PSS at open, after the tabs and after the cycles (module doc).
const PSS_MAX_KB: u64 = 20 * 1024;
/// 20 cycles through the tabs grow the anonymous memory by at most this over the first full cycle,
/// as the terminal version's `CYCLES_GROWTH_MAX_KB`.
const CYCLES_GROWTH_MAX_KB: u64 = 1024;
/// First bound of the peak resident size (`VmHWM`, read before closing).
const PEAK_RSS_MAX_KB: u64 = 28 * 1024;
const CYCLES: usize = 20;
/// The tabs `Tab` walks through, the last one wrapping to Home.
const TABS: usize = 8;
/// One visit: the tab's refresh asks the fakes and the answer is drawn.
const VISIT_MS: u32 = 400;
const SETTLE: Duration = Duration::from_millis(1500);
/// The idle window of the wake-up test.
const IDLE: Duration = Duration::from_secs(5);
/// The loop's turn (`alpheus_center::app::run::TURN`, which this crate does not depend on).
const TURN: Duration = Duration::from_millis(100);
const DELAY: Duration = Duration::from_secs(15);
const COLORS: &str = "bg = \"#102030\"\nfg = \"#e0e0e0\"\naccent = \"#ffaa00\"\nmuted = \"#808080\"\nsurface = \"#203040\"\nerror = \"#ff5555\"\nok = \"#55ff55\"\n";

fn require_release(debug_assertions: bool) {
    assert!(
        !debug_assertions,
        "run with --release: these bounds are tuned for the release programs — \
         cargo build --release -p alpheus -p alpheus-surface && cargo test --release -p alpheus-daemon --test center_memory -- --include-ignored"
    );
}

#[test]
fn require_release_panics_only_on_a_debug_build() {
    require_release(false);
    assert!(std::panic::catch_unwind(|| require_release(true)).is_err(), "a debug build must refuse to run these bound tests");
}

/// One reading of a process's memory, in KB.
#[derive(Debug, Clone, Copy)]
struct Memory {
    pss: u64,
    anon: u64,
}

fn field_kb(text: &str, name: &str) -> u64 {
    text.lines()
        .find_map(|l| l.strip_prefix(name))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or_else(|| panic!("{name} in /proc"))
}

fn memory_kb(pid: u32) -> Memory {
    let t = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).expect("the surface is still running");
    Memory { pss: field_kb(&t, "Pss:"), anon: field_kb(&t, "Anonymous:") }
}

fn peak_rss_kb(pid: u32) -> u64 {
    field_kb(&fs::read_to_string(format!("/proc/{pid}/status")).expect("the surface is still running"), "VmHWM:")
}

/// The loop's wake-ups so far: `voluntary_ctxt_switches` of the main thread (`/proc/<pid>/status`
/// is the thread group leader's, where the loop runs).
fn wakeups(pid: u32) -> u64 {
    let t = fs::read_to_string(format!("/proc/{pid}/status")).expect("the process is still running");
    field_kb(&t, "voluntary_ctxt_switches:")
}

/// The surface in its own process group on `sway`, started as `alpheus` with no TTY.
struct Surface {
    child: GroupChild,
}

impl Surface {
    fn start(sway: &Sway) -> Surface {
        let home = &sway.runtime;
        let config = home.join("config/alpheus");
        fs::create_dir_all(&config).unwrap();
        fs::write(config.join("colors.toml"), COLORS).unwrap();
        let bin = home.join("bin");
        fakes::fake_tools(&bin);
        let no_bus = format!("unix:path={}", home.join("no-bus").display());
        let mut command = Command::new(center_binary());
        command
            .env_clear()
            .env("PATH", &bin)
            .env("HOME", home)
            .env("XDG_RUNTIME_DIR", home)
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_STATE_HOME", home.join("state"))
            .env("XDG_CACHE_HOME", home.join("cache"))
            .env("WAYLAND_DISPLAY", &sway.wayland)
            .env("DBUS_SESSION_BUS_ADDRESS", &no_bus)
            .env("DBUS_SYSTEM_BUS_ADDRESS", &no_bus)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        Surface { child: GroupChild::spawn(&mut command) }
    }

    fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Waits for the process to end, 15 s at most.
    fn exit(&mut self) -> Option<std::process::ExitStatus> {
        let t = Instant::now();
        while t.elapsed() < DELAY {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            thread::sleep(Duration::from_millis(50));
        }
        None
    }

    /// Whether anything of the group this child leads is left.
    fn group_is_empty(&self) -> bool {
        let pgid = self.child.id().to_string();
        !Command::new("pgrep").args(["-g", &pgid]).stdout(Stdio::null()).status().unwrap().success()
    }
}

/// Waits for the box on the screen: any pixel the empty output (black) does not have.
fn wait_for_box(sway: &Sway) {
    let shown = sway.wait_for_screen("HEADLESS-1", |s| {
        (0..s.height).step_by(4).any(|y| (0..s.width).step_by(4).any(|x| s.at(x, y) != Some([0, 0, 0])))
    });
    assert!(shown, "the box never showed");
}

/// Keys for the box through wtype (its virtual keyboard binds as the capability appears, so it waits
/// 400 ms first); `args` are wtype's own.
fn keys(sway: &Sway, args: &[&str]) {
    let mut all = vec!["-s", "400"];
    all.extend_from_slice(args);
    assert!(wtype(sway, &all).success(), "wtype");
}

/// `n` Tab presses, `gap_ms` apart, in one wtype run.
fn tabs(sway: &Sway, n: usize, gap_ms: u32) {
    let gap = gap_ms.to_string();
    let mut args: Vec<&str> = Vec::with_capacity(n * 4);
    for _ in 0..n {
        args.extend(["-k", "Tab", "-s", &gap]);
    }
    keys(sway, &args);
}

#[test]
#[ignore = "release only, headless sway and wtype: see the module doc"]
fn center_surface_pss_open_walk_close() {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start("center-memory", 1);
    let mut surface = Surface::start(&sway);
    wait_for_box(&sway);
    thread::sleep(SETTLE);
    let pid = surface.pid();
    let open = memory_kb(pid);
    tabs(&sway, TABS, VISIT_MS);
    thread::sleep(SETTLE);
    let visited = memory_kb(pid);
    // The Diag tab, the last one, read its units: every tab was really visited.
    let calls = fs::read_to_string(sway.runtime.join("bin/calls")).unwrap_or_default();
    for tool in ["wpctl", "nmcli", "bluetoothctl", "systemctl"] {
        assert!(calls.lines().any(|l| l == tool), "{tool} never asked: {calls}");
    }
    tabs(&sway, CYCLES * TABS, 60);
    thread::sleep(SETTLE);
    let cycled = memory_kb(pid);
    let peak = peak_rss_kb(pid);
    println!(
        "surface PSS: open {} KB, every tab visited {} KB, after {CYCLES} more cycles {} KB; anonymous {} / {} / {} KB; peak RSS {peak} KB",
        open.pss, visited.pss, cycled.pss, open.anon, visited.anon, cycled.anon
    );
    assert!(open.pss <= PSS_MAX_KB, "PSS at open {} KB > {PSS_MAX_KB} KB", open.pss);
    assert!(visited.pss <= PSS_MAX_KB, "PSS after every tab {} KB > {PSS_MAX_KB} KB", visited.pss);
    assert!(cycled.pss <= PSS_MAX_KB, "PSS after the cycles {} KB > {PSS_MAX_KB} KB", cycled.pss);
    assert!(
        cycled.anon <= visited.anon + CYCLES_GROWTH_MAX_KB,
        "{CYCLES} cycles grew the anonymous memory: {} -> {} KB",
        visited.anon,
        cycled.anon
    );
    assert!(peak <= PEAK_RSS_MAX_KB, "peak RSS {peak} KB > {PEAK_RSS_MAX_KB} KB");
    // Every call the tabs made was one a fake answers: none fell through.
    let unexpected = fs::read_to_string(sway.runtime.join("bin/unexpected")).unwrap_or_default();
    assert!(unexpected.is_empty(), "calls no fake answers (a backend's argv changed?): {unexpected}");
    keys(&sway, &["q"]);
    assert_eq!(surface.exit().and_then(|s| s.code()), Some(0), "q closes the surface cleanly");
}

/// The terminal version in a pseudo-terminal (the same fakes, no compositor), for the comparison.
struct Terminal {
    pid: i32,
    output: Arc<Mutex<Vec<u8>>>,
    _master: File,
}

impl Terminal {
    fn start(home: &Path) -> Terminal {
        let bin = home.join("bin");
        fakes::fake_tools(&bin);
        let runtime = home.join("runtime");
        fs::create_dir_all(&runtime).unwrap();
        let size = libc::winsize { ws_row: 36, ws_col: 120, ws_xpixel: 0, ws_ypixel: 0 };
        let (mut master, mut slave) = (-1, -1);
        // SAFETY: openpty(3) writes two new descriptors into the two ints; the name buffer is null
        // (not asked for), the termios null (defaults), the winsize a valid struct read only.
        let r = unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null(), &size) };
        assert_eq!(r, 0, "openpty: {}", std::io::Error::last_os_error());
        // SAFETY: both descriptors were just opened by openpty and are owned here alone.
        let (master, slave) = unsafe { (File::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
        let no_bus = format!("unix:path={}", runtime.join("no-bus").display());
        let mut command = Command::new(center_binary());
        command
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
        // SAFETY: between fork and exec only async-signal-safe syscalls: setsid(2) (its own session
        // and group, so the drop kills only it), ioctl(2) TIOCSCTTY, prctl(2) PDEATHSIG.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        #[allow(clippy::zombie_processes)] // reaped by pid in the drop
        let child = command.spawn().expect("the alpheus binary");
        let pid = child.id() as i32;
        drop(command);
        let output = Arc::new(Mutex::new(Vec::new()));
        // The pty must be drained, or the child blocks once its buffer is full.
        let (mut reader, sink) = (master.try_clone().unwrap(), output.clone());
        thread::spawn(move || {
            let mut buf = [0u8; 16384];
            while let Ok(n @ 1..) = reader.read(&mut buf) {
                sink.lock().unwrap().extend_from_slice(&buf[..n]);
            }
        });
        Terminal { pid, output, _master: master }
    }

    fn drew(&self) -> bool {
        let needle = b"\x1b[?1049h";
        self.output.lock().unwrap().windows(needle.len()).any(|w| w == needle)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // SAFETY: kill(2) on the group our child leads (setsid at spawn), not reaped yet so still
        // ours, never -1 nor 0; then waitpid(2) reaps it.
        unsafe {
            libc::kill(-self.pid, libc::SIGKILL);
            libc::waitpid(self.pid, std::ptr::null_mut(), 0);
        }
    }
}

/// The wake-ups of `pid` over `IDLE`.
fn idle_wakeups(pid: u32) -> u64 {
    let before = wakeups(pid);
    thread::sleep(IDLE);
    wakeups(pid) - before
}

#[test]
#[ignore = "release only, headless sway: see the module doc"]
fn center_surface_at_rest_wakes_no_more_than_the_terminal() {
    require_release(cfg!(debug_assertions));
    // The terminal version first: the loop's own cadence, one turn per `TURN`.
    let home = TempDir::new("alpheus-center-memory-terminal");
    let terminal = Terminal::start(&home.0);
    let t = Instant::now();
    while !terminal.drew() {
        assert!(t.elapsed() < DELAY, "the terminal version never drew");
        thread::sleep(Duration::from_millis(20));
    }
    thread::sleep(SETTLE);
    let terminal_wakeups = idle_wakeups(terminal.pid as u32);
    drop(terminal);

    let sway = Sway::start("center-wakeups", 1);
    let surface = Surface::start(&sway);
    wait_for_box(&sway);
    thread::sleep(SETTLE);
    let surface_wakeups = idle_wakeups(surface.pid());
    // One turn per `TURN` at most, 10 % for the timer's slack, and five for the window's edges (three
    // runs read 51, 55 and 55 for the surface and 54 for the terminal version, against 50 turns). A
    // repaint of every turn reads thousands.
    let turns = IDLE.as_millis() / TURN.as_millis();
    let bound = turns as u64 * 11 / 10 + 5;
    println!("wake-ups over {IDLE:?} at rest: surface {surface_wakeups}, terminal {terminal_wakeups}, bound {bound}");
    assert!(surface_wakeups <= bound, "the surface woke {surface_wakeups} times in {IDLE:?}, more than one turn per TURN (+10 %): {bound}");
    assert!(
        surface_wakeups <= terminal_wakeups + terminal_wakeups / 10 + 2,
        "the surface woke {surface_wakeups} times, the terminal version {terminal_wakeups}"
    );
}

#[test]
#[ignore = "release only, headless sway and wtype: see the module doc"]
fn center_surface_leaves_nothing_after_close() {
    require_release(cfg!(debug_assertions));
    let sway = Sway::start("center-leaves", 1);
    let mut surface = Surface::start(&sway);
    wait_for_box(&sway);
    let pid = surface.pid();
    keys(&sway, &["q"]);
    assert_eq!(surface.exit().and_then(|s| s.code()), Some(0), "q ends the process, successfully");
    assert!(!Path::new(&format!("/proc/{pid}")).exists(), "our pid is gone");
    assert!(surface.group_is_empty(), "no child of our group is left");
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| (0..s.height)
            .step_by(4)
            .all(|y| (0..s.width).step_by(4).all(|x| s.at(x, y) == Some([0, 0, 0])))),
        "nothing of the box is left"
    );
}
