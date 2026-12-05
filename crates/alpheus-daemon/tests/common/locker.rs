//! A test locker: a minimal `ext-session-lock-v1` client on the disposable headless sway, on a
//! thread of the test. It locks, paints a plain lock surface on every output, and unlocks on
//! command. Never the user's compositor: it connects to the socket path it is given, which a test
//! takes from its own `Sway`. Not a module of `common` (whose `mod.rs` sits at its size ceiling): a
//! test declares it with `#[path]`.

#![allow(dead_code)]

use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_shm, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, EventQueue, QueueHandle};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::session_lock::{
    SessionLock, SessionLockHandler, SessionLockState, SessionLockSurface, SessionLockSurfaceConfigure,
};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The lock surfaces' colour, ARGB.
pub const LOCK_COLOUR: u32 = 0xff_30_10_60;
pub const LOCK_RGB: [u8; 3] = [0x30, 0x10, 0x60];
const WITHIN: Duration = Duration::from_secs(10);

struct State {
    registry: RegistryState,
    outputs: OutputState,
    shm: Shm,
    pool: SlotPool,
    locked: bool,
    finished: bool,
    painted: usize,
    buffers: Vec<Buffer>,
}

impl SessionLockHandler for State {
    fn locked(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        self.locked = true;
    }

    fn finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        self.finished = true;
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: SessionLockSurface, c: SessionLockSurfaceConfigure, _: u32) {
        let (w, h) = c.new_size;
        let (buffer, bytes) = self.pool.create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888).unwrap();
        for px in bytes.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&LOCK_COLOUR.to_le_bytes());
        }
        buffer.attach_to(surface.wl_surface()).unwrap();
        surface.wl_surface().damage_buffer(0, 0, w as i32, h as i32);
        surface.wl_surface().commit();
        self.buffers.push(buffer);
        self.painted += 1;
    }
}

impl CompositorHandler for State {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ShmHandler for State {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_dispatch2!(State);
delegate_registry!(State);

/// Dispatches for at most `wait`; a protocol error is a panic.
fn pump(queue: &mut EventQueue<State>, state: &mut State, wait: Duration) {
    queue.flush().expect("flush");
    queue.dispatch_pending(state).expect("protocol error");
    let Some(guard) = queue.prepare_read() else { return };
    let mut fd = libc::pollfd { fd: std::os::fd::AsRawFd::as_raw_fd(&guard.connection_fd()), events: libc::POLLIN, revents: 0 };
    // SAFETY: one valid pollfd, the connection's socket, alive for the call.
    if unsafe { libc::poll(&mut fd, 1, wait.as_millis() as i32) } > 0 {
        guard.read().expect("protocol error");
        queue.dispatch_pending(state).expect("protocol error");
    }
}

/// The session lock held by a thread of the test until `unlock`.
pub struct Locker {
    unlock: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Locker {
    /// Locks the compositor at `socket` (an absolute path) and returns once every output shows a
    /// lock surface.
    pub fn lock(socket: &Path) -> Locker {
        let socket: PathBuf = socket.to_path_buf();
        let (ready_tx, ready) = channel();
        let (unlock, commands) = channel::<()>();
        let thread = std::thread::spawn(move || run(&socket, &ready_tx, &commands));
        ready.recv_timeout(WITHIN).expect("sway never locked");
        Locker { unlock: Some(unlock), thread: Some(thread) }
    }

    /// Unlocks and waits until the compositor has seen it.
    pub fn unlock(mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        drop(self.unlock.take());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Locker {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(socket: &Path, ready: &Sender<()>, commands: &Receiver<()>) {
    let connection = Connection::from_socket(UnixStream::connect(socket).unwrap()).unwrap();
    let (globals, mut queue) = registry_queue_init::<State>(&connection).unwrap();
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).unwrap();
    let shm = Shm::bind(&globals, &qh).unwrap();
    let pool = SlotPool::new(4096, &shm).unwrap();
    let lock_state = SessionLockState::new(&globals, &qh);
    let mut state = State {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        shm,
        pool,
        locked: false,
        finished: false,
        painted: 0,
        buffers: Vec::new(),
    };
    queue.roundtrip(&mut state).unwrap();
    let lock = lock_state.lock(&qh).expect("sway offers ext-session-lock-v1");
    let outputs: Vec<_> = state.outputs.outputs().collect();
    let surfaces: Vec<_> = outputs.iter().map(|o| lock.create_lock_surface(compositor.create_surface(&qh), o, &qh)).collect();
    let end = Instant::now() + WITHIN;
    while !(state.locked && state.painted >= surfaces.len()) {
        assert!(!state.finished, "sway refused the lock");
        assert!(Instant::now() < end, "sway never locked");
        pump(&mut queue, &mut state, Duration::from_millis(50));
    }
    queue.roundtrip(&mut state).unwrap();
    let _ = ready.send(());
    // Serves the compositor until the test lets go of the sender.
    while let Err(TryRecvError::Empty) = commands.try_recv() {
        pump(&mut queue, &mut state, Duration::from_millis(50));
    }
    lock.unlock();
    drop(surfaces);
    queue.roundtrip(&mut state).unwrap();
}
