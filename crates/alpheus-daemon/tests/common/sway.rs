//! The headless sway of the integration tests: a disposable Wayland compositor with virtual
//! outputs, its virtual keyboard and pointer, screenshots, and the small owners (`GroupChild`,
//! `TempDir`) that keep a test from leaving anything behind. It uses nothing of the daemon, so
//! another test crate can include this file by `#[path]`.
#![allow(dead_code)]

use smithay_client_toolkit::reexports::client::globals::{GlobalListContents, registry_queue_init};
use smithay_client_toolkit::reexports::client::protocol::{wl_pointer, wl_registry, wl_seat};
use smithay_client_toolkit::reexports::client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop};
use smithay_client_toolkit::reexports::protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use smithay_client_toolkit::reexports::protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1;
use smithay_client_toolkit::reexports::protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use smithay_client_toolkit::reexports::protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1;
use std::cell::OnceCell;
use std::os::fd::AsFd;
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
    born: Instant,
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
delegate_noop!(NoEvents: ignore ZwpVirtualKeyboardManagerV1);
delegate_noop!(NoEvents: ignore ZwpVirtualKeyboardV1);

/// The keymap of `VirtualKeyboard`: two named layouts, one key. Sway never applies its `input`
/// configuration to a virtual keyboard (the client's keymap is kept), so the layouts it reports
/// and switches between are these.
const TWO_LAYOUTS: &str = r#"xkb_keymap {
xkb_keycodes "alpheus" { minimum = 8; maximum = 255; <AC01> = 38; };
xkb_types "alpheus" { include "complete" };
xkb_compat "alpheus" { include "complete" };
xkb_symbols "alpheus" { name[Group1] = "English (US)"; name[Group2] = "French"; key <AC01> { [ a ], [ q ] }; };
};
"#;

/// A virtual keyboard on THIS test's headless sway with two layouts, "English (US)" then
/// "French" (`TWO_LAYOUTS`): the seat has no other keyboard with a named layout (wtype's keymap
/// names none), so `input type:keyboard xkb_switch_layout next` switches this one, and Sway sends
/// its `input` event. Gone with the value. Connected through sway's socket path, never
/// WAYLAND_DISPLAY.
pub struct VirtualKeyboard {
    _connection: Connection,
    _queue: EventQueue<NoEvents>,
    _keyboard: ZwpVirtualKeyboardV1,
}

impl VirtualPointer {
    fn create(sway: &Sway) -> VirtualPointer {
        let stream = UnixStream::connect(sway.runtime.join(&sway.wayland)).unwrap();
        let connection = Connection::from_socket(stream).unwrap();
        let (globals, mut queue) = registry_queue_init::<NoEvents>(&connection).unwrap();
        let qh = queue.handle();
        let manager: ZwlrVirtualPointerManagerV1 = globals.bind(&qh, 1..=2, ()).expect("zwlr_virtual_pointer_manager_v1");
        let pointer = manager.create_virtual_pointer(None, &qh, ());
        queue.roundtrip(&mut NoEvents).unwrap();
        VirtualPointer { _connection: connection, _queue: queue, _pointer: pointer, born: Instant::now() }
    }

    /// The pointer moved to (x, y) of the output at the layout's origin (`OUTPUT_SIZE`): a real
    /// motion event, which `seat - cursor set` is not while a button is held (sway sends none
    /// during the implicit grab).
    fn motion(&self, x: u32, y: u32) {
        let time = self.born.elapsed().as_millis() as u32;
        self._pointer.motion_absolute(time, x, y, OUTPUT_SIZE.0, OUTPUT_SIZE.1);
        self._pointer.frame();
        let _ = self._connection.flush();
    }

    /// Button `code` (evdev, 0x110 is the left one) down or up.
    fn button(&self, code: u32, down: bool) {
        let time = self.born.elapsed().as_millis() as u32;
        let state = if down { wl_pointer::ButtonState::Pressed } else { wl_pointer::ButtonState::Released };
        self._pointer.button(time, code, state);
        self._pointer.frame();
        let _ = self._connection.flush();
    }
}

/// The headless output's size in px: what `VirtualPointer::motion` maps its coordinates onto.
pub const OUTPUT_SIZE: (u32, u32) = (1280, 720);

impl Sway {
    pub fn start(name: &str, outputs: u32) -> Sway {
        Sway::start_with_config(name, outputs, "")
    }

    /// `start` with `config` as sway's configuration (a `mode` block, for one: Sway defines modes
    /// only while it reads its configuration).
    pub fn start_with_config(name: &str, outputs: u32, config: &str) -> Sway {
        Sway::launch(name, outputs, config, false)
    }

    /// `start` with sway's debug log in `<runtime>/sway.log`: the lock's tests read the
    /// compositor's own word ("session locked", "session lock abandoned"); sway's IPC has no lock state.
    pub fn start_logged(name: &str, outputs: u32) -> Sway {
        Sway::launch(name, outputs, "", true)
    }

    /// sway's log so far (empty unless `start_logged`).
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

    fn launch(name: &str, outputs: u32, config: &str, logged: bool) -> Sway {
        let runtime = env::temp_dir().join(format!("alpheus-it-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&runtime);
        fs::create_dir_all(&runtime).unwrap();
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
        let conf = runtime.join("sway.conf");
        fs::write(&conf, config).unwrap();
        let log = if logged { Stdio::from(fs::File::create(runtime.join("sway.log")).unwrap()) } else { Stdio::null() };
        let mut command = Command::new("sway");
        command
            .arg("-c")
            .arg(&conf)
            .args(if logged { &["-d"][..] } else { &[][..] })
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .env("HOME", &runtime)
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("WLR_BACKENDS", "headless")
            .env("WLR_HEADLESS_OUTPUTS", outputs.to_string())
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .env("WLR_RENDERER", "pixman")
            // Session D-Bus bus unreachable, on purpose: without this, the
            // nixpkgs wrapper script relays through `dbus-run-session
            // sway-unwrapped …` as soon as it finds neither a variable nor
            // `$XDG_RUNTIME_DIR/bus` (our temporary directory is empty).
            // `dbus-run-session` then FORKS its own children (`dbus-daemon`,
            // the compositor): a `prctl(PDEATHSIG)` set on the process we
            // launch (see below) does not cover them, since that flag isn't
            // carried across a fork, only across an exec. With this
            // variable set (even unreachable), the wrapper execs
            // `sway-unwrapped` DIRECTLY (a plain exec, same PID we track):
            // sway runs just fine with no real bus in a headless session
            // (verified: same tests, all green). Also checked with a
            // dedicated probe, outside this repository: without this
            // variable, killing the process that launched sway leaves
            // `dbus-daemon` and the compositor orphaned despite
            // PDEATHSIG; with it, everything dies.
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/alpheus-no-bus")
            .stdout(Stdio::null())
            .stderr(log)
            // Its own process group (pgid = its own pid): in case, despite
            // the variable above, some version of sway still went through a
            // relay that forks (defense in depth, not only for this one
            // case). `Drop` below kills the whole group, not just this PID.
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

    /// Whether THIS sway advertises the global `interface` (`ext_data_control_manager_v1`...): an
    /// older compositor has fewer of them, and a test that names one asks first.
    pub fn offers(&self, interface: &str) -> bool {
        let stream = UnixStream::connect(self.runtime.join(&self.wayland)).unwrap();
        let connection = Connection::from_socket(stream).unwrap();
        let (globals, _queue) = registry_queue_init::<NoEvents>(&connection).unwrap();
        globals.contents().with_list(|list| list.iter().any(|g| g.interface == interface))
    }

    /// A new `VirtualKeyboard` on this sway, once sway has its keymap (a round trip).
    pub fn keyboard(&self) -> VirtualKeyboard {
        let stream = UnixStream::connect(self.runtime.join(&self.wayland)).unwrap();
        let connection = Connection::from_socket(stream).unwrap();
        let (globals, mut queue) = registry_queue_init::<NoEvents>(&connection).unwrap();
        let qh = queue.handle();
        let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=7, ()).expect("wl_seat");
        let manager: ZwpVirtualKeyboardManagerV1 = globals.bind(&qh, 1..=1, ()).expect("zwp_virtual_keyboard_manager_v1");
        let keyboard = manager.create_virtual_keyboard(&seat, &qh, ());
        // The keymap travels as a file descriptor, NUL-terminated; the file lives in this sway's
        // own runtime directory.
        static KEYMAPS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = KEYMAPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let path = self.runtime.join(format!("keymap-{n}"));
        fs::write(&path, [TWO_LAYOUTS.as_bytes(), b"\0"].concat()).unwrap();
        let file = fs::File::open(&path).unwrap();
        // 1: WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1.
        keyboard.keymap(1, file.as_fd(), TWO_LAYOUTS.len() as u32 + 1);
        queue.roundtrip(&mut NoEvents).unwrap();
        VirtualKeyboard { _connection: connection, _queue: queue, _keyboard: keyboard }
    }

    /// Command to THIS test's headless sway (its own IPC socket).
    pub fn command(&self, cmd: &str) {
        let ok = Command::new("swaymsg").arg("-s").arg(&self.ipc).arg(cmd).stdout(Stdio::null()).status().unwrap().success();
        assert!(ok, "swaymsg {cmd}");
    }

    /// The first click or scroll creates the virtual pointer and leaves the
    /// clients 300 ms to bind their wl_pointer.
    fn ensure_pointer(&self) {
        if self.pointer.get().is_none() {
            let _ = self.pointer.set(VirtualPointer::create(self));
            thread::sleep(Duration::from_millis(300));
        }
    }

    /// `seat - cursor set <x> <y>` (layout coordinates), then press and release
    /// `button` ("button1" left, "button3" right, "button2" middle).
    pub fn click(&self, x: u32, y: u32, button: &str) {
        self.ensure_pointer();
        self.command(&format!("seat - cursor set {x} {y}"));
        self.command(&format!("seat - cursor press {button}"));
        self.command(&format!("seat - cursor release {button}"));
    }

    /// A drag with the left button, through the virtual pointer: down at `from`, up at `to`, the
    /// motion in between a real event. `hold` ends the drag with the button still down.
    pub fn drag(&self, from: (u32, u32), to: (u32, u32), hold: bool) {
        self.ensure_pointer();
        let Some(pointer) = self.pointer.get() else { return };
        pointer.motion(from.0, from.1);
        thread::sleep(Duration::from_millis(60));
        pointer.button(0x110, true);
        thread::sleep(Duration::from_millis(60));
        pointer.motion(u32::midpoint(from.0, to.0), u32::midpoint(from.1, to.1));
        thread::sleep(Duration::from_millis(60));
        pointer.motion(to.0, to.1);
        thread::sleep(Duration::from_millis(60));
        if !hold {
            pointer.button(0x110, false);
        }
    }

    /// Lets go of the left button a `drag(.., hold = true)` kept down.
    pub fn release_drag(&self) {
        if let Some(pointer) = self.pointer.get() {
            pointer.button(0x110, false);
        }
    }

    /// `seat - cursor set <x> <y>` only: the pointer rests there (motion, no button).
    pub fn hover(&self, x: u32, y: u32) {
        self.ensure_pointer();
        self.command(&format!("seat - cursor set {x} {y}"));
    }

    /// `seat - cursor set <x> <y>`, then `notches` wheel notches towards
    /// `direction` ("up", "down", "left", "right"). sway's `cursor press
    /// button4…7` scrolls 1/120 of a notch per press, and a release scrolls
    /// again (Step 1): a notch is 120 presses, sent as one command list.
    pub fn scroll(&self, x: u32, y: u32, direction: &str, notches: u32) {
        let button = match direction {
            "up" => "button4",
            "down" => "button5",
            "left" => "button6",
            "right" => "button7",
            other => panic!("no wheel direction {other:?}"),
        };
        self.ensure_pointer();
        self.command(&format!("seat - cursor set {x} {y}"));
        let press = format!("seat - cursor press {button}");
        self.command(&vec![press.as_str(); 120 * notches as usize].join("; "));
    }

    /// Kills this sway's process group right away (see `Drop`): simulates a
    /// compositor crashing while the daemon is running, without waiting for
    /// the test to end.
    pub fn kill(&mut self) {
        let pgid = self.child.id() as i32;
        // SAFETY: as in `Drop`, kill(2) towards the group this sway
        // received at launch (`process_group(0)`).
        unsafe { libc::kill(-pgid, libc::SIGKILL) };
        let _ = self.child.wait();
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

/// A child run in its own process group (never the test's), its stderr discarded: on drop, even
/// while a failed assert unwinds, the whole group is killed and the child reaped. A fake that a
/// failure leaves behind (the `Fifo` fake's `cat`) would never exit, and would hold the caller's
/// pipe open (`cargo test | tail` hanging). Once the test reaped the child itself (`wait`,
/// `try_wait`), its pid, and so its group id, may already be someone else's: never signalled then.
pub struct GroupChild {
    child: Child,
    reaped: bool,
}

impl GroupChild {
    pub fn spawn(command: &mut Command) -> GroupChild {
        GroupChild { child: command.process_group(0).stderr(Stdio::null()).spawn().unwrap(), reaped: false }
    }

    /// `Child::wait`, remembering that the child is reaped.
    pub fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        let status = self.child.wait()?;
        self.reaped = true;
        Ok(status)
    }

    /// `Child::try_wait`, remembering when the child is reaped.
    pub fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        let status = self.child.try_wait()?;
        self.reaped |= status.is_some();
        Ok(status)
    }

    pub fn reaped(&self) -> bool {
        self.reaped
    }
}

impl std::ops::Deref for GroupChild {
    type Target = Child;
    fn deref(&self) -> &Child {
        &self.child
    }
}

impl std::ops::DerefMut for GroupChild {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.child
    }
}

impl Drop for GroupChild {
    fn drop(&mut self) {
        if self.reaped {
            return;
        }
        // SAFETY: plain kill(2) on our child's own group (process_group(0) at spawn), not reaped
        // yet: still ours, never -1 nor 0.
        unsafe { libc::kill(-(self.child.id() as i32), libc::SIGKILL) };
        let _ = self.child.wait();
    }
}

/// A test's own temporary directory, removed on drop (even while a failed assert unwinds).
pub struct TempDir(pub PathBuf);

impl TempDir {
    /// `$TMPDIR/<name>-<pid>`, emptied first.
    pub fn new(name: &str) -> TempDir {
        let dir = env::temp_dir().join(format!("{name}-{}", std::process::id()));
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

impl Sway {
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

    /// y of the first workspace's rect, from THIS test's sway (its own IPC socket): where tiled
    /// windows start (sway's default gaps are 0), below the space reserved at the top by exclusive
    /// zones and their margins. None if swaymsg fails or prints no rect.
    pub fn workspace_y(&self) -> Option<u32> {
        let out = Command::new("swaymsg").arg("-s").arg(&self.ipc).args(["-t", "get_workspaces", "-r"]).output().ok()?;
        let text = String::from_utf8(out.stdout).ok()?;
        let rect = &text[text.find("\"rect\"")?..];
        let after = rect[rect.find("\"y\"")? + 3..].trim_start().strip_prefix(':')?.trim_start();
        let end = after.find(|c: char| !c.is_ascii_digit())?;
        after[..end].parse().ok()
    }

    /// The seat's `focus` from sway's `get_seats`: 0 while a layer surface holds the keyboard (a
    /// bar that is `Exclusive`), a container's id otherwise. None if swaymsg fails.
    pub fn seat_focus(&self) -> Option<u64> {
        let out = Command::new("swaymsg").arg("-s").arg(&self.ipc).args(["-t", "get_seats", "-r"]).output().ok()?;
        let text = String::from_utf8(out.stdout).ok()?;
        let after = text[text.find("\"focus\"")? + 7..].trim_start().strip_prefix(':')?.trim_start();
        let end = after.find(|c: char| !c.is_ascii_digit())?;
        after[..end].parse().ok()
    }

    /// Screenshots `output` until `ok` holds, 10 s at most: the daemon paints asynchronously.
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
