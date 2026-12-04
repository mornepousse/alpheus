//! The go/no-go probe of the lock screen's drawing: does the compositor accept a lock surface
//! whose 1×1 buffer a `wp_viewport` stretches to the configured size, plus a small desynchronised
//! subsurface with an empty input region carrying the content? (`ext-session-lock-v1` wants the
//! surface's size to match the configure; with a viewport that size is the destination.)
//!
//! Not the locker: a protocol client of its own, on the isolated headless sway only. It stays as
//! the regression check of the compositor's behaviour. Needs headless sway and grim (`nix develop`):
//! `cargo test -p alpheus-daemon --test session_lock_viewport -- --include-ignored`.
//!
//! Opt-in override for a nested or throwaway compositor: `ALPHEUS_PROBE_WAYLAND_SOCKET` (an absolute
//! socket path) and, to check the colours, `ALPHEUS_PROBE_OUTPUT` (its output's name). The probe
//! then starts no sway and kills nothing, and refuses the process's own session socket.

mod common;

use common::Sway;
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_shm, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, EventQueue, QueueHandle, delegate_noop};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::session_lock::{
    SessionLock, SessionLockHandler, SessionLockState, SessionLockSurface, SessionLockSurfaceConfigure,
};
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::subcompositor::SubcompositorState;
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const DELAY: Duration = Duration::from_secs(10);

/// The background's marker: ARGB `0xff_c0_10_80`.
const MARKER: u32 = 0xff_c0_10_80;
const MARKER_RGB: [u8; 3] = [0xc0, 0x10, 0x80];
/// The content's colour: ARGB `0xff_20_a0_40`.
const CONTENT: u32 = 0xff_20_a0_40;
const CONTENT_RGB: [u8; 3] = [0x20, 0xa0, 0x40];
const CONTENT_SIZE: (u32, u32) = (64, 32);

/// How many rows the destination falls short of the configure: 0 in the probe, 1 in the mutation
/// (one row short) that proves it bites.
const DESTINATION_SHORT_BY: u32 = 0;

struct Probe {
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    shm: Shm,
    pool: SlotPool,
    viewporter: WpViewporter,
    subcompositor: SubcompositorState,
    locked: bool,
    finished: bool,
    size: Option<(u32, u32)>,
    painted: bool,
    // Kept alive while locked.
    keep: Vec<Box<dyn std::any::Any>>,
}

impl Probe {
    /// Answers the configure: the background (1×1, stretched by the viewport), then the content.
    fn paint(&mut self, qh: &QueueHandle<Probe>, surface: &SessionLockSurface, (w, h): (u32, u32)) {
        let parent = surface.wl_surface();

        let (bg, bytes) = self.pool.create_buffer(1, 1, 4, wl_shm::Format::Argb8888).unwrap();
        bytes[..4].copy_from_slice(&MARKER.to_le_bytes());
        let viewport = self.viewporter.get_viewport(parent, qh, ());
        viewport.set_destination(w as i32, (h - DESTINATION_SHORT_BY) as i32);
        bg.attach_to(parent).unwrap();
        parent.damage_buffer(0, 0, 1, 1);
        parent.commit();

        let (cw, ch) = CONTENT_SIZE;
        let (sub, child) = self.subcompositor.create_subsurface(parent.clone(), qh);
        sub.set_desync();
        sub.set_position(((w - cw) / 2) as i32, ((h - ch) / 2) as i32);
        let empty = Region::new(&self.compositor).unwrap();
        child.set_input_region(Some(empty.wl_region()));
        let (content, bytes) = self.pool.create_buffer(cw as i32, ch as i32, cw as i32 * 4, wl_shm::Format::Argb8888).unwrap();
        for px in bytes.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&CONTENT.to_le_bytes());
        }
        content.attach_to(&child).unwrap();
        child.damage_buffer(0, 0, cw as i32, ch as i32);
        child.commit();
        // The subsurface's position is double-buffered state of its parent.
        parent.commit();
        self.painted = true;
        self.keep.push(Box::new((bg, content, viewport, sub, child, empty)));
    }
}

impl SessionLockHandler for Probe {
    fn locked(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        self.locked = true;
    }

    fn finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        self.finished = true;
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        surface: SessionLockSurface,
        configure: SessionLockSurfaceConfigure,
        _: u32,
    ) {
        let size = configure.new_size;
        self.size = Some(size);
        if !self.painted {
            self.paint(qh, &surface, size);
            self.keep.push(Box::new(surface));
        }
    }
}

impl CompositorHandler for Probe {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for Probe {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ShmHandler for Probe {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Probe {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_dispatch2!(Probe);
delegate_registry!(Probe);
delegate_noop!(Probe: ignore WpViewporter);
delegate_noop!(Probe: ignore WpViewport);

/// Dispatches until `done` holds or `DELAY` passes; a protocol error is a panic, with the
/// compositor's own words.
fn pump(queue: &mut EventQueue<Probe>, probe: &mut Probe, done: impl Fn(&Probe) -> bool) -> bool {
    let end = Instant::now() + DELAY;
    while !done(probe) {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        queue.flush().expect("flush");
        queue.dispatch_pending(probe).expect("protocol error");
        if done(probe) {
            break;
        }
        let Some(guard) = queue.prepare_read() else { continue };
        let mut fd = libc::pollfd { fd: std::os::fd::AsRawFd::as_raw_fd(&guard.connection_fd()), events: libc::POLLIN, revents: 0 };
        // SAFETY: one valid pollfd, the connection's socket, alive for the call.
        let ready = unsafe { libc::poll(&mut fd, 1, left.min(Duration::from_millis(100)).as_millis() as i32) };
        if ready > 0 {
            guard.read().expect("protocol error");
        }
    }
    true
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn a_viewport_sized_lock_surface_is_accepted() {
    // Opt-in: an absolute socket path of a nested or throwaway compositor, never a display name
    // and never a fallback to WAYLAND_DISPLAY. Unset: the disposable headless sway.
    let external = std::env::var_os(EXTERNAL_SOCKET).map(PathBuf::from);
    let sway = match &external {
        Some(path) => {
            refuse_the_live_session(path);
            None
        }
        None => Some(Sway::start("lock-viewport", 1)),
    };
    if let Some(sway) = &sway {
        for global in ["ext_session_lock_manager_v1", "wp_viewporter"] {
            if !sway.offers(global) {
                common::skip("a_viewport_sized_lock_surface_is_accepted", &format!("sway does not offer {global}"));
                return;
            }
        }
    }
    let socket = external.clone().unwrap_or_else(|| {
        let sway = sway.as_ref().unwrap();
        sway.runtime.join(&sway.wayland)
    });
    let stream = UnixStream::connect(&socket).unwrap();
    let connection = Connection::from_socket(stream).unwrap();
    let (globals, mut queue) = registry_queue_init::<Probe>(&connection).unwrap();
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).unwrap();
    let shm = Shm::bind(&globals, &qh).unwrap();
    let pool = SlotPool::new(4096, &shm).unwrap();
    let lock_state = SessionLockState::new(&globals, &qh);
    let lock = lock_state.lock(&qh).unwrap();
    let mut probe = Probe {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        shm,
        pool,
        viewporter: globals.bind(&qh, 1..=1, ()).unwrap(),
        subcompositor: SubcompositorState::bind(compositor.wl_compositor().clone(), &globals, &qh).unwrap(),
        compositor,
        locked: false,
        finished: false,
        size: None,
        painted: false,
        keep: Vec::new(),
    };
    queue.roundtrip(&mut probe).unwrap();
    let output = probe.outputs.outputs().next().expect("sway has an output");
    let surface = probe.compositor.create_surface(&qh);
    let lock_surface = lock.create_lock_surface(surface, &output, &qh);
    probe.keep.push(Box::new(lock_surface.clone()));

    assert!(pump(&mut queue, &mut probe, |p| p.locked || p.finished), "sway never answered the lock");
    assert!(!probe.finished, "sway refused the lock");
    assert!(pump(&mut queue, &mut probe, |p| p.painted), "no configure");
    let (w, h) = probe.size.unwrap();
    assert_ne!((w, h), (0, 0));
    // A round trip each way: sway checks the size on commit and answers a mismatch with an error.
    queue.roundtrip(&mut probe).expect("protocol error after the commit");
    queue.roundtrip(&mut probe).expect("protocol error after the commit");

    let (cw, ch) = CONTENT_SIZE;
    let output_name = match &sway {
        Some(_) => Some("HEADLESS-1".to_string()),
        None => std::env::var(EXTERNAL_OUTPUT).ok(),
    };
    let Some(output_name) = output_name else {
        common::skip("a_viewport_sized_lock_surface_is_accepted", "colours skipped: ALPHEUS_PROBE_OUTPUT is not set");
        return finish(probe, queue, lock, lock_state, &connection);
    };
    let grab = || match &sway {
        Some(sway) => sway.screenshot(&output_name),
        None => grim(&socket, &output_name),
    };
    let t = Instant::now();
    while grab().is_none_or(|s| s.at(0, 0) != Some(MARKER_RGB)) {
        assert!(t.elapsed() < DELAY, "the background's top-left is not the marker");
        std::thread::sleep(Duration::from_millis(50));
    }
    let shot = grab().expect("grim");
    assert_eq!((shot.width, shot.height), (w, h));
    assert_eq!(shot.at(w - 1, h - 1), Some(MARKER_RGB), "the background does not reach the bottom-right");
    assert_eq!(shot.at(w / 2, h / 2), Some(CONTENT_RGB), "the content is not at the centre");
    assert_eq!(shot.at((w - cw) / 2 - 1, h / 2), Some(MARKER_RGB), "the content is wider than its buffer");
    assert_eq!(shot.at(w / 2, (h - ch) / 2 - 1), Some(MARKER_RGB), "the content is taller than its buffer");

    finish(probe, queue, lock, lock_state, &connection);
}

/// Unlocks, round-trips and disconnects.
fn finish(mut probe: Probe, mut queue: EventQueue<Probe>, lock: SessionLock, lock_state: SessionLockState, connection: &Connection) {
    probe.keep.clear();
    lock.unlock();
    queue.roundtrip(&mut probe).expect("protocol error at unlock");
    drop(lock_state);
    drop(probe);
    drop(queue);
    connection.flush().unwrap();
}

/// The override: an absolute socket path of a compositor that is not the session's.
const EXTERNAL_SOCKET: &str = "ALPHEUS_PROBE_WAYLAND_SOCKET";
/// With the override, the output to screenshot (`grim -o`); unset, the colours are not checked.
const EXTERNAL_OUTPUT: &str = "ALPHEUS_PROBE_OUTPUT";

/// True when `path` sits in the owner's runtime directory (`/run/user/<uid>`, or `runtime`, the
/// real `XDG_RUNTIME_DIR`): where the live compositor's socket is, whatever `WAYLAND_DISPLAY` says
/// (it is unset over ssh or from a TTY). Compared as written and with symlinks resolved.
fn in_the_live_runtime_dir(path: &Path, uid: u32, runtime: Option<&Path>) -> bool {
    let run_user = PathBuf::from(format!("/run/user/{uid}"));
    let live = |dir: &Path| {
        dir == run_user
            || runtime.is_some_and(|r| dir == r)
            || dir.canonicalize().is_ok_and(|d| d == run_user || runtime.is_some_and(|r| r.canonicalize().is_ok_and(|r| d == r)))
    };
    path.parent().is_some_and(live) || path.canonicalize().ok().is_some_and(|p| p.parent().is_some_and(live))
}

/// Panics when `path` is not absolute or is in the owner's runtime directory: the probe takes a
/// real session lock and must never reach the live compositor.
fn refuse_the_live_session(path: &Path) {
    assert!(path.is_absolute(), "ALPHEUS_PROBE_WAYLAND_SOCKET must be an absolute socket path");
    // SAFETY: getuid(2) cannot fail.
    let uid = unsafe { libc::getuid() };
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    assert!(!in_the_live_runtime_dir(path, uid, runtime.as_deref()), "refusing to lock the live session");
}

#[test]
fn the_live_runtime_directory_is_refused_whatever_the_environment() {
    let runtime = Path::new("/somewhere/runtime");
    assert!(in_the_live_runtime_dir(Path::new("/run/user/1000/wayland-1"), 1000, None), "the uid's directory, no env at all");
    assert!(in_the_live_runtime_dir(Path::new("/somewhere/runtime/wayland-0"), 1000, Some(runtime)), "the real XDG_RUNTIME_DIR");
    assert!(!in_the_live_runtime_dir(Path::new("/run/user/1001/wayland-1"), 1000, None), "another uid's directory is not ours");
    assert!(!in_the_live_runtime_dir(Path::new("/tmp/probe-sway/wayland-1"), 1000, Some(runtime)), "a private compositor is let through");
}

/// `output` of the compositor at `socket`, read with grim; `WAYLAND_DISPLAY` is set in grim's own
/// environment only.
fn grim(socket: &Path, output: &str) -> Option<common::Ppm> {
    let out = Command::new("grim")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("XDG_RUNTIME_DIR", socket.parent()?)
        .env("WAYLAND_DISPLAY", socket)
        .args(["-t", "ppm", "-o", output, "-"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| common::Ppm::parse(&out.stdout)).flatten()
}
