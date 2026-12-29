//! The headless sway of the lock's integration tests: a disposable Wayland compositor with virtual
//! outputs, a virtual pointer and screenshots. The guard group's own copy of the part it uses of the
//! bar's harness, so that no test reads another product's files.

use smithay_client_toolkit::reexports::client::globals::{GlobalListContents, registry_queue_init};
use smithay_client_toolkit::reexports::client::protocol::{wl_registry, wl_seat};
use smithay_client_toolkit::reexports::client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop};
use smithay_client_toolkit::reexports::protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use smithay_client_toolkit::reexports::protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1;
use std::cell::OnceCell;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

pub struct Sway {
    pub runtime: PathBuf,
    pub wayland: String,
    pub ipc: PathBuf,
    child: Child,
    /// Created by the first `click`, kept for this sway's lifetime.
    pointer: OnceCell<VirtualPointer>,
}

/// A wlr virtual pointer on THIS test's headless sway. Without an input
/// device (WLR_LIBINPUT_NO_DEVICES) the seat has no pointer capability, so no
/// client ever gets a wl_pointer and `seat - cursor press` reaches nobody
/// (checked with wayland-info: `capabilities:` empty). This device gives the
/// seat its pointer; the cursor itself is moved and pressed by `swaymsg`.
/// Connected through sway's socket path, never WAYLAND_DISPLAY.
struct VirtualPointer {
    _connection: Connection,
    _queue: EventQueue<NoEvents>,
    _pointer: ZwlrVirtualPointerV1,
}

/// The virtual pointer's protocol objects send no event this harness reads.
struct NoEvents;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for NoEvents {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
delegate_noop!(NoEvents: ignore ZwlrVirtualPointerManagerV1);
delegate_noop!(NoEvents: ignore ZwlrVirtualPointerV1);
delegate_noop!(NoEvents: ignore wl_seat::WlSeat);

impl VirtualPointer {
    fn create(sway: &Sway) -> VirtualPointer {
        let stream = UnixStream::connect(sway.runtime.join(&sway.wayland)).unwrap();
        let connection = Connection::from_socket(stream).unwrap();
        let (globals, mut queue) = registry_queue_init::<NoEvents>(&connection).unwrap();
        let qh = queue.handle();
        let manager: ZwlrVirtualPointerManagerV1 = globals.bind(&qh, 1..=2, ()).expect("zwlr_virtual_pointer_manager_v1");
        let pointer = manager.create_virtual_pointer(None, &qh, ());
        queue.roundtrip(&mut NoEvents).unwrap();
        VirtualPointer { _connection: connection, _queue: queue, _pointer: pointer }
    }
}

impl Sway {
    /// A sway with its debug log in `<runtime>/sway.log`: the lock's tests read the compositor's
    /// own word ("session locked", "session lock abandoned"); sway's IPC has no lock state.
    pub fn start_logged(name: &str, outputs: u32) -> Sway {
        let runtime = env::temp_dir().join(format!("alpheus-it-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&runtime);
        fs::create_dir_all(&runtime).unwrap();
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
        let conf = runtime.join("sway.conf");
        fs::write(&conf, "").unwrap();
        let log = Stdio::from(fs::File::create(runtime.join("sway.log")).unwrap());
        let mut command = Command::new("sway");
        command
            .arg("-c")
            .arg(&conf)
            .arg("-d")
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .env("HOME", &runtime)
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("WLR_BACKENDS", "headless")
            .env("WLR_HEADLESS_OUTPUTS", outputs.to_string())
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .env("WLR_RENDERER", "pixman")
            // Session D-Bus bus unreachable, on purpose: without this, the nixpkgs wrapper script
            // relays through `dbus-run-session`, which forks `dbus-daemon` and the compositor, and
            // PDEATHSIG (below) does not cross a fork. With the variable set, even unreachable, the
            // wrapper execs `sway-unwrapped` directly, same PID.
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/alpheus-no-bus")
            .stdout(Stdio::null())
            .stderr(log)
            // Its own process group (pgid = its own pid): in case some version of sway still went
            // through a relay that forks. `Drop` below kills the whole group, not just this PID.
            .process_group(0);
        // SAFETY: `pre_exec` itself (the closure runs in the child, between
        // the fork and the exec) — it makes only one syscall (prctl),
        // async-signal-safe, nothing else. If THIS PROCESS (the test) is
        // itself killed with no warning (SIGKILL: `Drop` does not run,
        // nothing kills sway), the kernel then sends SIGKILL to sway when we
        // die, instead of letting it survive, reparented to PID 1.
        unsafe {
            command.pre_exec(|| {
                // SAFETY: prctl(2) only writes a flag of the calling
                // process (the child, after the fork); no shared memory
                // touched.
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        let child = command.spawn().expect("sway not found: run these tests inside `nix develop`");
        // Stored in `Sway` right away: its Drop kills and waits for sway
        // even if the wait below panics (no zombie sway left behind).
        let mut sway = Sway { runtime: runtime.clone(), wayland: String::new(), ipc: PathBuf::new(), child, pointer: OnceCell::new() };
        let start = Instant::now();
        loop {
            let names: Vec<String> =
                fs::read_dir(&runtime).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            let wayland = names.iter().find(|n| n.starts_with("wayland-") && !n.ends_with(".lock")).cloned();
            let ipc = names.iter().find(|n| n.starts_with("sway-ipc.")).map(|n| runtime.join(n));
            if let (Some(wayland), Some(ipc)) = (wayland, ipc) {
                sway.wayland = wayland;
                sway.ipc = ipc;
                return sway;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "headless sway does not start");
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// sway's log so far.
    pub fn log(&self) -> String {
        fs::read_to_string(self.runtime.join("sway.log")).unwrap_or_default()
    }

    pub fn wait_for_log(&self, needle: &str, timeout: Duration) -> bool {
        let t = Instant::now();
        while t.elapsed() < timeout {
            if self.log().contains(needle) {
                return true;
            }
            thread::sleep(Duration::from_millis(50));
        }
        false
    }

    /// Command to THIS test's headless sway (its own IPC socket).
    pub fn command(&self, cmd: &str) {
        let ok = Command::new("swaymsg").arg("-s").arg(&self.ipc).arg(cmd).stdout(Stdio::null()).status().unwrap().success();
        assert!(ok, "swaymsg {cmd}");
    }

    /// `seat - cursor set <x> <y>` (layout coordinates), then press and release
    /// `button` ("button1" left, "button3" right, "button2" middle). The first click creates the
    /// virtual pointer and leaves the clients 300 ms to bind their wl_pointer.
    pub fn click(&self, x: u32, y: u32, button: &str) {
        if self.pointer.get().is_none() {
            let _ = self.pointer.set(VirtualPointer::create(self));
            thread::sleep(Duration::from_millis(300));
        }
        self.command(&format!("seat - cursor set {x} {y}"));
        self.command(&format!("seat - cursor press {button}"));
        self.command(&format!("seat - cursor release {button}"));
    }

    /// `output` of THIS test's headless sway, read with grim (wlr-screencopy). None if grim fails.
    pub fn screenshot(&self, output: &str) -> Option<Ppm> {
        let out = Command::new("grim")
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env("WAYLAND_DISPLAY", &self.wayland)
            .args(["-t", "ppm", "-o", output, "-"])
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        Ppm::parse(&out.stdout)
    }

    /// Screenshots `output` until `ok` holds, 10 s at most: the lock paints asynchronously.
    pub fn wait_for_screen(&self, output: &str, ok: impl Fn(&Ppm) -> bool) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(10) {
            if self.screenshot(output).is_some_and(|s| ok(&s)) {
                return true;
            }
            thread::sleep(Duration::from_millis(50));
        }
        false
    }
}

impl Drop for Sway {
    fn drop(&mut self) {
        // The whole group (see `process_group(0)` above), not just this
        // PID: `dbus-run-session`, `dbus-daemon` and the compositor it
        // started share this pgid, never the test session's.
        let pgid = self.child.id() as i32;
        // SAFETY: kill(2) towards a group WE created at this launch
        // (process_group(0)), never -1 nor 0.
        unsafe { libc::kill(-pgid, libc::SIGKILL) };
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.runtime);
    }
}

/// A binary PPM (P6, maxval 255), as grim writes it.
pub struct Ppm {
    pub width: u32,
    pub height: u32,
    data: Vec<u8>,
}

impl Ppm {
    pub fn parse(bytes: &[u8]) -> Option<Ppm> {
        // "P6", width, height, maxval, each followed by whitespace; the raster after one byte.
        let mut fields = Vec::new();
        let mut i = 0;
        while fields.len() < 4 {
            while bytes.get(i)?.is_ascii_whitespace() {
                i += 1;
            }
            let start = i;
            while !bytes.get(i)?.is_ascii_whitespace() {
                i += 1;
            }
            fields.push(std::str::from_utf8(&bytes[start..i]).ok()?.to_string());
        }
        if fields[0] != "P6" || fields[3] != "255" {
            return None;
        }
        let (width, height) = (fields[1].parse().ok()?, fields[2].parse().ok()?);
        Some(Ppm { width, height, data: bytes.get(i + 1..)?.to_vec() })
    }

    /// (r, g, b) at (x, y); None outside the image.
    pub fn at(&self, x: u32, y: u32) -> Option<[u8; 3]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let o = ((y * self.width + x) * 3) as usize;
        Some([*self.data.get(o)?, *self.data.get(o + 1)?, *self.data.get(o + 2)?])
    }
}

/// wtype against the headless compositor only (WAYLAND_DISPLAY = sway.wayland).
pub fn wtype(sway: &Sway, args: &[&str]) -> std::process::ExitStatus {
    wtype_spawn(sway, args).wait().expect("wtype not found: run these tests inside `nix develop`")
}

/// Like `wtype`, but does not wait: the seat's only keyboard is wtype's own virtual keyboard, gone
/// when its process exits.
///
/// Returns a guard, not the raw `Child`: a test that panics between the spawn and the explicit
/// `wait()` must still not leave a `wtype` process running against the headless compositor.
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

/// A spawned `wtype` process: killed and waited on drop if never explicitly `wait()`-ed.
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

/// Asserts that `ticks` of CPU over an at-rest `window` are no spin.
pub fn assert_no_spin(ticks: u64, window: Duration, what: &str) {
    let allowed = (REST_TICKS * window.as_secs().div_ceil(5)).max(REST_TICKS);
    assert!(ticks <= allowed, "{what}: {ticks} CPU ticks in {window:?} at rest (≤ {allowed}): the loop spins");
}
