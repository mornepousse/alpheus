//! The Wayland side of the lock (spec § 1, § 2):
//! - one ext-session-lock-v1 lock, asked for at once;
//! - one lock surface per output, created as each output is announced (the compositor sends
//!   `locked` once the outputs show one; sway even says it before the client knows its outputs) and
//!   at once for an output plugged in later;
//! - full-size shm buffers, at most two per surface, from one pool per surface (plan Decision 13).
//!
//! Nothing here unlocks but `auth_answer` (a guardrail counts it). A panic, an error, a signal, the
//! connection dying or the compositor ending the lock all leave the session locked.

use crate::auth::{Children, Expiry};
use crate::date::{self, Names};
use crate::field::{Action, Field};
use crate::layout;
use crate::log::write as log;
use crate::minute::{MinuteTimer, Tick};
use crate::screen::{Painter, View};
use crate::secret::wipe_bytes;
use crate::wire::{Decoder, Verdict};
use alpheus_demon::clock::{self, LocalTime};
use alpheus_demon::deadline::DeadlineTimer;
use alpheus_demon::keys::{Key, Mods, translate};
use alpheus_demon::retired::Retired;
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction, RegistrationToken};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::globals::{GlobalList, registry_queue_init};
use smithay_client_toolkit::reexports::client::protocol::{wl_keyboard, wl_output, wl_seat, wl_shm, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::session_lock::{
    SessionLock, SessionLockHandler, SessionLockState, SessionLockSurface, SessionLockSurfaceConfigure,
};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{
    delegate_compositor, delegate_keyboard, delegate_output, delegate_registry, delegate_seat, delegate_session_lock, delegate_shm,
    registry_handlers,
};
use std::io::{ErrorKind, Read};
use std::os::unix::net::UnixStream;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const EXIT_UNLOCKED: i32 = 0;
pub const EXIT_ERROR: i32 = 1;
pub const EXIT_REFUSED: i32 = 2;
/// One buffer shown, one painted while the compositor still holds the first; never a third.
pub const MAX_BUFFERS: usize = 2;

/// What `finished` means (spec § 1): before `locked` the compositor refused (another lock screen),
/// so exit 2 having drawn nothing; after it, the compositor ended the lock itself, so exit 0.
pub fn finished_exit(locked: bool) -> (i32, &'static str) {
    if locked {
        (EXIT_UNLOCKED, "the compositor ended the lock")
    } else {
        (EXIT_REFUSED, "the compositor refused the lock (another lock screen?)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferPlan {
    Reuse(usize),
    Add,
    ReplaceOldest,
    /// The size changed: drop them all, then add.
    Restart,
}

/// Which buffer to paint, from each buffer's (size, still held by the compositor).
pub fn plan_buffer(buffers: &[((u32, u32), bool)], want: (u32, u32)) -> BufferPlan {
    if buffers.iter().any(|(size, _)| *size != want) {
        return BufferPlan::Restart;
    }
    if let Some(i) = buffers.iter().position(|(_, busy)| !busy) {
        return BufferPlan::Reuse(i);
    }
    if buffers.len() < MAX_BUFFERS { BufferPlan::Add } else { BufferPlan::ReplaceOldest }
}

/// What one byte from the child gives: its verdict once whole, and whether the child spoke garbage
/// (its decoder is poisoned, nothing more can be trusted from it): the session then drops it.
fn feed(decoder: &mut Decoder, byte: u8) -> (Option<Verdict>, bool) {
    let verdict = decoder.push(byte);
    (verdict, decoder.poisoned())
}

/// A send error that leaves the child as it was: only `InvalidInput`, raised before any byte is
/// written. Every other error may have left a partial frame on a live child, which is dropped.
fn child_kept(kind: ErrorKind) -> bool {
    kind == ErrorKind::InvalidInput
}

/// A failed send: the attempt is wiped either way (plan Decision 5), whatever the child's fate.
/// Returns whether the child stays (`child_kept`), in which case the field says "unavailable".
fn send_failed(field: &mut Field, kind: ErrorKind, now: Instant) -> bool {
    if child_kept(kind) {
        field.unsent(now);
        true
    } else {
        field.wipe();
        false
    }
}

/// Zeroes the text sctk allocated for a key, then drops the event (plan Decision 18).
fn forget(event: KeyEvent) {
    if let Some(mut text) = event.utf8 {
        // SAFETY: zero bytes are valid UTF-8; the String is dropped right after.
        wipe_bytes(unsafe { text.as_bytes_mut() });
    }
}

struct Painted {
    buffer: Buffer,
    /// Physical px.
    size: (u32, u32),
    /// The surface generation this buffer last got a full paint for (`LockSurface::generation`).
    generation: u64,
}

struct LockSurface {
    output: wl_output::WlOutput,
    name: String,
    lock_surface: SessionLockSurface,
    pool: Option<SlotPool>,
    buffers: Vec<Painted>,
    /// Logical size of the last configure; (0, 0) before the first: nothing is committed until then.
    size: (u32, u32),
    scale: i32,
    /// Bumped when the whole surface must be painted again (the minute, a configure, a scale, the
    /// field moving): a buffer from an older generation gets a full paint, never a field-only one.
    generation: u64,
}

pub struct App {
    handle: LoopHandle<'static, App>,
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    shm: Shm,
    conn: Connection,
    seats: SeatState,
    seat: Option<wl_seat::WlSeat>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    /// Released keyboards, dropped after `dispatch`, never inside it (retired.rs's module doc).
    retired: Retired<wl_keyboard::WlKeyboard>,
    /// The lock surface with the keyboard: the field's output.
    focus: Option<wl_surface::WlSurface>,
    mods: Mods,
    caps: bool,
    field: Field,
    /// The child in use speaks in pieces: its reply is decoded here (reset with each watch).
    decoder: Decoder,
    /// One timer for what ends on a deadline: the field's message (2 s) and the check in flight (30 s).
    deadline: DeadlineTimer,
    _lock_state: SessionLockState,
    lock: Option<SessionLock>,
    locked: bool,
    surfaces: Vec<LockSurface>,
    children: Children,
    link_token: Option<RegistrationToken>,
    painter: Painter,
    names: Names,
    /// "HH:MM" and the date line, refreshed each minute.
    time: String,
    date: String,
    /// The one timer at rest: the next wall-clock minute boundary (None if it could not be made).
    minute: Option<MinuteTimer>,
    exit: Option<i32>,
}

/// Connects, locks, and runs until the lock ends; returns the exit code (plan Decision 8).
pub fn run(children: Children, painter: Painter, names: Names) -> i32 {
    let conn = match Connection::connect_to_env() {
        Ok(c) => c,
        Err(e) => {
            log(&format!("no Wayland session: {e}"));
            return EXIT_ERROR;
        }
    };
    let (globals, queue) = match registry_queue_init::<App>(&conn) {
        Ok(x) => x,
        Err(e) => {
            log(&format!("Wayland registry: {e}"));
            return EXIT_ERROR;
        }
    };
    let qh = queue.handle();
    let mut event_loop: EventLoop<'static, App> = match EventLoop::try_new() {
        Ok(l) => l,
        Err(e) => {
            log(&format!("event loop: {e}"));
            return EXIT_ERROR;
        }
    };
    let mut app = match App::new(&globals, &qh, conn.clone(), event_loop.handle(), children, painter, names) {
        Ok(a) => a,
        Err(m) => {
            log(&m);
            return EXIT_ERROR;
        }
    };
    if WaylandSource::new(conn, queue).insert(event_loop.handle()).is_err() {
        log("cannot watch the Wayland connection");
        return EXIT_ERROR;
    }
    app.watch_link();
    app.minute_watch();
    if !app.field.is_locked() {
        log("the password buffer is not locked in memory");
    }
    loop {
        if let Some(code) = app.exit {
            app.field.wipe();
            return code;
        }
        if let Err(e) = event_loop.dispatch(None, &mut app) {
            // The connection (or the compositor) died: never unlock; the compositor keeps the
            // session locked and shows its own fallback.
            app.field.wipe();
            log(&format!("Wayland connection lost: {e}"));
            return EXIT_ERROR;
        }
        app.retired.drain();
    }
}

impl App {
    fn new(
        globals: &GlobalList,
        qh: &QueueHandle<App>,
        conn: Connection,
        handle: LoopHandle<'static, App>,
        children: Children,
        painter: Painter,
        names: Names,
    ) -> Result<App, String> {
        let compositor = CompositorState::bind(globals, qh).map_err(|e| format!("wl_compositor: {e}"))?;
        let shm = Shm::bind(globals, qh).map_err(|e| format!("wl_shm: {e}"))?;
        let lock_state = SessionLockState::new(globals, qh);
        let lock = lock_state.lock(qh).map_err(|e| format!("the compositor offers no ext-session-lock-v1: {e}"))?;
        Ok(App {
            handle,
            registry: RegistryState::new(globals),
            outputs: OutputState::new(globals, qh),
            compositor,
            shm,
            conn,
            seats: SeatState::new(globals, qh),
            seat: None,
            keyboard: None,
            retired: Retired::default(),
            focus: None,
            mods: Mods::default(),
            caps: false,
            field: Field::new(),
            decoder: Decoder::new(),
            deadline: DeadlineTimer::new(),
            _lock_state: lock_state,
            lock: Some(lock),
            locked: false,
            surfaces: Vec::new(),
            children,
            link_token: None,
            painter,
            names,
            time: String::new(),
            date: String::new(),
            minute: None,
            exit: None,
        })
    }

    /// A lock surface for `output`, unless it has one (a second is the fatal `duplicate_output`)
    /// or the lock is ending.
    fn cover(&mut self, qh: &QueueHandle<App>, output: wl_output::WlOutput) {
        if self.exit.is_some() || self.surfaces.iter().any(|s| s.output == output) {
            return;
        }
        let Some(lock) = self.lock.as_ref() else { return };
        let info = self.outputs.info(&output);
        let name = info.as_ref().and_then(|i| i.name.clone()).unwrap_or_else(|| format!("output {}", output.id().protocol_id()));
        let scale = info.as_ref().map_or(1, |i| i.scale_factor.max(1));
        let lock_surface = lock.create_lock_surface(self.compositor.create_surface(qh), &output, qh);
        log(&format!("covering {name}"));
        self.surfaces.push(LockSurface { output, name, lock_surface, pool: None, buffers: Vec::new(), size: (0, 0), scale, generation: 0 });
    }

    fn surface_of(&self, wl: &wl_surface::WlSurface) -> Option<usize> {
        self.surfaces.iter().position(|s| s.lock_surface.wl_surface() == wl)
    }

    /// The output the field is on: the one whose lock surface has the keyboard, else the first.
    fn active(&self) -> Option<usize> {
        let focused = layout::focused(self.focus.as_ref(), self.surfaces.iter().map(|s| s.lock_surface.wl_surface()));
        layout::active(focused, self.surfaces.len())
    }

    /// Paints surface `i`: everything, or (`partial`) the field's rows only, into a buffer already
    /// showing this generation; any other buffer gets everything.
    fn paint(&mut self, i: usize, partial: bool) {
        let active = self.active();
        let App { surfaces, shm, painter, time, date, field, caps, .. } = self;
        let Some(s) = surfaces.get_mut(i) else { return };
        let (w, h) = s.size;
        if w == 0 || h == 0 {
            return; // before the first configure: never commit (commit_before_first_ack)
        }
        let e = s.scale.max(1);
        let ue = e as u32;
        let (pw, ph) = (w.saturating_mul(ue), h.saturating_mul(ue));
        let pool = match s.pool.as_mut() {
            Some(p) => p,
            None => match SlotPool::new(pw as usize * ph as usize * 4, shm) {
                Ok(p) => s.pool.insert(p),
                Err(err) => {
                    log(&format!("{}: no shm pool: {err}", s.name));
                    return;
                }
            },
        };
        // At most MAX_BUFFERS of them: no allocation for a keystroke.
        let mut states = [((0, 0), false); MAX_BUFFERS];
        for (slot, b) in states.iter_mut().zip(&s.buffers) {
            *slot = (b.size, b.buffer.slot().has_active_buffers());
        }
        let index = match plan_buffer(states.get(..s.buffers.len().min(MAX_BUFFERS)).unwrap_or(&[]), (pw, ph)) {
            BufferPlan::Reuse(k) => k,
            plan => {
                if plan == BufferPlan::Restart {
                    s.buffers.clear();
                }
                if plan == BufferPlan::ReplaceOldest && !s.buffers.is_empty() {
                    s.buffers.remove(0);
                }
                match pool.create_buffer(pw as i32, ph as i32, pw as i32 * 4, wl_shm::Format::Argb8888) {
                    Ok((buffer, _)) => s.buffers.push(Painted { buffer, size: (pw, ph), generation: u64::MAX }),
                    Err(err) => {
                        log(&format!("{}: no buffer {pw}x{ph}: {err}", s.name));
                        return;
                    }
                }
                s.buffers.len() - 1
            }
        };
        let generation = s.generation;
        let Some(painted) = s.buffers.get_mut(index) else { return };
        let full = !partial || painted.generation != generation;
        let Some(px) = painted.buffer.canvas(pool) else {
            log(&format!("{}: buffer unexpectedly busy", s.name));
            return;
        };
        let on_field = Some(i) == active;
        let view = View {
            time: time.as_str(),
            date: date.as_str(),
            field: on_field.then(|| field.show()),
            caps: *caps,
            detail: if on_field { field.detail() } else { None },
        };
        let (y0, y1) = if full {
            painter.full(px, pw, ph, e, &view);
            (0, ph)
        } else {
            painter.band(px, pw, ph, e, &view)
        };
        painted.generation = generation;
        let surface = s.lock_surface.wl_surface();
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, y0 as i32, pw as i32, y1.saturating_sub(y0) as i32);
        if painted.buffer.attach_to(surface).is_err() {
            return;
        }
        surface.commit();
    }

    /// Everything again on surface `i` (a new generation).
    fn refresh(&mut self, i: usize) {
        // Every full paint shows the time as it is now (a configure racing the minute, a resume).
        self.clock_now();
        if let Some(s) = self.surfaces.get_mut(i) {
            s.generation = s.generation.wrapping_add(1);
        }
        self.paint(i, false);
    }

    fn clock_now(&mut self) {
        let (t, _) = LocalTime::now();
        self.time = clock::format("%H:%M", &t);
        self.date = date::line(&t, &self.names);
    }

    /// Creates the minute timer, arms it and watches it: the locker's only wake-up at rest.
    fn minute_watch(&mut self) {
        let timer = match MinuteTimer::new() {
            Ok(t) => t,
            Err(e) => {
                log(&format!("minute timer: {e}; the clock will not advance"));
                return;
            }
        };
        let fd = match timer.fd().try_clone() {
            Ok(fd) => fd,
            Err(e) => {
                log(&format!("minute timer: cannot watch it: {e}; the clock will not advance"));
                return;
            }
        };
        self.minute = Some(timer);
        let inserted = self.handle.insert_source(Generic::new(fd, Interest::READ, Mode::Level), |_, _, app: &mut App| {
            app.minute_fire();
            Ok(PostAction::Continue)
        });
        if let Err(e) = inserted {
            log(&format!("minute timer: cannot watch it: {}", e.error));
        }
        self.minute_arm();
    }

    fn minute_arm(&self) {
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        if let Some(Err(e)) = self.minute.as_ref().map(|t| t.arm(secs)) {
            log(&format!("minute timer: {e}"));
        }
    }

    /// The minute turned, or the wall clock was stepped (a resume): read the time again, repaint every
    /// output, wait for the next boundary.
    fn minute_fire(&mut self) {
        if self.minute.as_ref().map(MinuteTimer::read) == Some(Tick::Nothing) {
            return;
        }
        for i in 0..self.surfaces.len() {
            self.refresh(i);
        }
        self.minute_arm();
    }

    /// Watches the child in use: its answer (one byte) or its end (EOF).
    fn watch_link(&mut self) {
        let Some(reader) = self.children.current().and_then(|l| l.reader().ok()) else { return };
        self.decoder = Decoder::new();
        let source = Generic::new(reader, Interest::READ, Mode::Level);
        let inserted = self.handle.insert_source(source, |_, stream, app: &mut App| {
            let mut byte = [0u8; 1];
            let mut r: &UnixStream = stream;
            match r.read(&mut byte) {
                Ok(1) => {
                    if app.child_said(byte[0]) {
                        // Garbage: this child is dropped like a dead one (its source ends here).
                        app.link_token = None;
                        app.child_lost();
                        return Ok(PostAction::Remove);
                    }
                    Ok(PostAction::Continue)
                }
                Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => Ok(PostAction::Continue),
                _ => {
                    // Our own source ends here (Remove): forget its token before anything re-registers.
                    app.link_token = None;
                    app.child_lost();
                    Ok(PostAction::Remove)
                }
            }
        });
        match inserted {
            Ok(token) => self.link_token = Some(token),
            Err(e) => log(&format!("authentication child: cannot watch it: {}", e.error)),
        }
    }

    /// One byte from the child: its reply, whole or in pieces. True if the child spoke garbage and
    /// must be dropped (the caller removes its watch, then `child_lost`, as on its EOF).
    fn child_said(&mut self, byte: u8) -> bool {
        let (verdict, garbage) = feed(&mut self.decoder, byte);
        if let Some(verdict) = verdict {
            self.auth_answer(verdict);
        }
        garbage
    }

    /// The child in use died (EOF on its socket).
    fn child_lost(&mut self) {
        let spare = self.children.lost();
        if spare {
            log("authentication child lost: the spare takes over");
            self.watch_link();
        } else {
            log("authentication unavailable: no child left; the session stays locked");
        }
        // The attempt in flight died with its child; with no child left nothing can answer.
        if self.field.checking() || !spare {
            self.field.unavailable();
        }
        self.deadline_sync();
        self.repaint_field();
    }

    /// The child's verdict on the attempt in flight. `Verdict::Ok` is the only way the lock ends by
    /// the locker's hand (spec § 1; guardrail `the_only_unlock_follows_the_ok_verdict`); the match
    /// names every verdict, so a new one can never fall into it.
    fn auth_answer(&mut self, verdict: Verdict) {
        if !self.field.checking() {
            log("authentication child: an answer nobody asked for (ignored)");
            return;
        }
        self.children.answered();
        match verdict {
            Verdict::Ok => {
                if let Some(lock) = self.lock.as_ref() {
                    lock.unlock();
                }
                // The compositor has the request before the process ends.
                let _ = self.conn.roundtrip();
                log("unlocked");
                self.exit = Some(EXIT_UNLOCKED);
                // No repaint, no timer sync: the lock is over (the deadline timer may stay armed;
                // it would fire harmlessly, the check's due being cleared).
                return;
            }
            Verdict::Fail => {
                log("authentication failed");
                self.field.failed(Instant::now());
            }
            Verdict::AccountRefused(message) => {
                log("authentication refused the account");
                self.field.refused(message);
            }
        }
        self.deadline_sync();
        self.repaint_field();
    }

    /// Enter: the typed password to the child in use (one attempt in flight at most).
    fn submit(&mut self) {
        match self.children.submit(self.field.secret(), Instant::now()) {
            Ok(()) => {
                self.field.submitted();
                log("checking a password");
            }
            Err(e) => {
                if send_failed(&mut self.field, e.kind(), Instant::now()) {
                    // Nothing was written: the attempt was never checked, the child stays.
                    log("authentication child: the attempt could not be sent");
                } else {
                    // Dead, or a partial frame may be on it: drop its watch from here (not inside
                    // its callback) and lose it (killed); the spare takes over.
                    if let Some(token) = self.link_token.take() {
                        self.handle.remove(token);
                    }
                    if !self.children.is_empty() {
                        self.child_lost();
                    }
                }
            }
        }
        self.deadline_sync();
        self.repaint_field();
    }

    /// The active output's field band.
    fn repaint_field(&mut self) {
        if let Some(i) = self.active() {
            self.paint(i, true);
        }
    }

    /// Arms the one timer at the earlier of the message's end and the check's deadline.
    fn deadline_sync(&mut self) {
        let deadline = match (self.field.deadline(), self.children.deadline()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let handle = self.handle.clone();
        self.deadline.sync(&handle, deadline, App::deadline_fire);
    }

    fn deadline_fire(app: &mut App, now: Instant) {
        app.deadline.fired();
        let expiry = app.children.expire(now);
        if expiry != Expiry::Pending {
            // The hung child was killed: its watch goes with it (its EOF is no news), never an unlock.
            if let Some(token) = app.link_token.take() {
                app.handle.remove(token);
            }
            if expiry == Expiry::SpareTookOver {
                log("authentication check timed out: the spare takes over");
                app.field.abandoned();
                app.watch_link();
            } else {
                log("authentication check timed out: no child left; the session stays locked");
                app.field.unavailable();
            }
            app.repaint_field();
        }
        if app.field.expire(now) {
            app.repaint_field();
        }
        app.deadline_sync();
    }

    /// A key press (never a repeat but Backspace's).
    fn key(&mut self, event: KeyEvent) {
        let key = translate(event.keysym, event.utf8.as_deref(), self.mods);
        forget(event);
        let Some(key) = key else { return };
        let can_submit = self.locked && self.children.current().is_some();
        match self.field.key(key, can_submit) {
            Action::Nothing => {}
            Action::Redraw => self.repaint_field(),
            Action::Submit => self.submit(),
            Action::TooLong => {
                self.field.too_long(Instant::now());
                self.repaint_field();
            }
        }
        self.deadline_sync();
    }

    /// Only Backspace repeats (spec § 2), and only on the keyboard in use.
    fn repeated(&mut self, keyboard: &wl_keyboard::WlKeyboard, event: KeyEvent) {
        let backspace = self.keyboard.as_ref() == Some(keyboard) && translate(event.keysym, None, self.mods) == Some(Key::Backspace);
        if backspace {
            self.key(event);
        } else {
            forget(event);
        }
    }

    fn keyboard_gone(&mut self) {
        if let Some(k) = self.keyboard.take() {
            if k.version() >= 3 {
                k.release();
            }
            self.retired.hold(k);
        }
        self.mods = Mods::default();
    }
}

impl SessionLockHandler for App {
    fn locked(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        self.locked = true;
        log("session locked");
    }

    fn finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: SessionLock) {
        let (code, why) = finished_exit(self.locked);
        log(why);
        // After `finished`, destroy is legal: dropping the lock sends it.
        self.lock = None;
        self.exit = Some(code);
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        lock_surface: SessionLockSurface,
        configure: SessionLockSurfaceConfigure,
        _: u32,
    ) {
        let Some(i) = self.surface_of(lock_surface.wl_surface()) else { return };
        if let Some(s) = self.surfaces.get_mut(i) {
            s.size = configure.new_size;
            log(&format!("painted {} {}x{} at scale {}", s.name, s.size.0, s.size.1, s.scale));
        }
        self.refresh(i);
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, factor: i32) {
        let Some(i) = self.surface_of(surface) else { return };
        let factor = factor.max(1);
        if self.surfaces.get(i).is_some_and(|s| s.scale != factor) {
            if let Some(s) = self.surfaces.get_mut(i) {
                s.scale = factor;
            }
            self.refresh(i);
        }
    }

    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}

    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}

    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.cover(qh, output);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let Some(info) = self.outputs.info(&output) else { return };
        let Some(i) = self.surfaces.iter().position(|s| s.output == output) else { return };
        let scale = info.scale_factor.max(1);
        let mut changed = false;
        if let Some(s) = self.surfaces.get_mut(i) {
            if let Some(name) = info.name {
                s.name = name;
            }
            changed = s.scale != scale;
            s.scale = scale;
        }
        if changed {
            self.refresh(i);
        }
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        if let Some(i) = self.surfaces.iter().position(|s| s.output == output) {
            let was_active = self.active() == Some(i);
            let gone = self.surfaces.remove(i);
            // The focus is held by identity, so an earlier surface going shifts nothing; the focused
            // one going leaves it dangling: the field falls back to the first output.
            self.focus = layout::focus_after_removal(self.focus.take(), gone.lock_surface.wl_surface());
            log(&format!("{} gone", gone.name));
            // The field moves to the new first output at once, before any keyboard enter.
            if let Some(next) = layout::refresh_after_removal(was_active, self.surfaces.len()) {
                self.refresh(next);
            }
        }
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, c: Capability) {
        if c != Capability::Keyboard || self.keyboard.is_some() {
            return;
        }
        let repeat = Box::new(|app: &mut App, keyboard: &wl_keyboard::WlKeyboard, event: KeyEvent| app.repeated(keyboard, event));
        match self.seats.get_keyboard_with_repeat(qh, &seat, None, self.handle.clone(), repeat) {
            Ok(k) => {
                self.keyboard = Some(k);
                self.seat = Some(seat);
            }
            Err(e) => log(&format!("keyboard: {e}")),
        }
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat, c: Capability) {
        if c == Capability::Keyboard && self.seat.as_ref() == Some(&seat) {
            self.keyboard_gone();
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.seat.as_ref() == Some(&seat) {
            self.keyboard_gone();
            self.seat = None;
        }
    }
}

impl KeyboardHandler for App {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        let before = self.active();
        self.focus = Some(surface.clone());
        let after = self.active();
        if before != after {
            for i in [before, after].into_iter().flatten() {
                self.refresh(i);
            }
            if let Some(name) = after.and_then(|i| self.surfaces.get(i)).map(|s| s.name.clone()) {
                log(&format!("the field is on {name}"));
            }
        }
    }

    /// The field stays where it was until another surface gets the keyboard.
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}

    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.key(event);
    }

    /// The repeat the seat's keyboard asks for goes through the callback, to the same place.
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, keyboard: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.repeated(keyboard, event);
    }

    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        forget(event);
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.mods = Mods { ctrl: m.ctrl, shift: m.shift, alt: m.alt, logo: m.logo };
        if m.caps_lock != self.caps {
            self.caps = m.caps_lock;
            self.repaint_field();
        }
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(App);
delegate_output!(App);
delegate_shm!(App);
delegate_session_lock!(App);
delegate_seat!(App);
delegate_keyboard!(App);
delegate_registry!(App);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finished_before_locked_is_a_refusal() {
        assert_eq!(finished_exit(false).0, EXIT_REFUSED);
        assert_eq!(finished_exit(true).0, EXIT_UNLOCKED);
        assert!(finished_exit(false).1.contains("refused"));
    }

    #[test]
    fn garbage_from_the_child_drops_it_and_only_an_unwritten_attempt_keeps_it() {
        use crate::wire::{FAIL, OK};
        let mut d = Decoder::new();
        assert_eq!(feed(&mut d, OK), (Some(Verdict::Ok), false));
        assert_eq!(feed(&mut d, FAIL), (Some(Verdict::Fail), false));
        assert_eq!(feed(&mut d, 0x7f), (Some(Verdict::Fail), true), "garbage reads as FAIL and drops the child");
        assert_eq!(feed(&mut d, OK), (None, true), "nothing more from it, never an OK");
        assert!(child_kept(ErrorKind::InvalidInput), "nothing was written: the child stays");
        for kind in [
            ErrorKind::BrokenPipe,
            ErrorKind::ConnectionReset,
            ErrorKind::NotConnected,
            ErrorKind::WouldBlock,
            ErrorKind::TimedOut,
            ErrorKind::Other,
        ] {
            assert!(!child_kept(kind), "{kind}: a partial frame may be on the child, which is dropped");
        }
    }

    #[test]
    fn a_failed_send_wipes_the_attempt_whatever_becomes_of_the_child() {
        let typed = || {
            let mut f = Field::new();
            for c in "plover".chars() {
                f.key(alpheus_demon::keys::Key::Char(c), true);
            }
            f
        };
        for kind in [ErrorKind::InvalidInput, ErrorKind::BrokenPipe, ErrorKind::Other] {
            let mut f = typed();
            assert!(!f.secret().is_empty());
            let kept = send_failed(&mut f, kind, Instant::now());
            assert_eq!(kept, kind == ErrorKind::InvalidInput);
            assert!(f.secret().is_empty(), "{kind}: the attempt is wiped");
        }
    }

    #[test]
    fn buffers_are_reused_added_then_replaced() {
        let s = (100, 50);
        assert_eq!(plan_buffer(&[], s), BufferPlan::Add);
        assert_eq!(plan_buffer(&[(s, true)], s), BufferPlan::Add, "the shown one is held: a second");
        assert_eq!(plan_buffer(&[(s, true), (s, false)], s), BufferPlan::Reuse(1));
        assert_eq!(plan_buffer(&[(s, true), (s, true)], s), BufferPlan::ReplaceOldest, "never a third");
        assert_eq!(plan_buffer(&[(s, false)], (200, 50)), BufferPlan::Restart, "a new size drops them all");
    }
}
