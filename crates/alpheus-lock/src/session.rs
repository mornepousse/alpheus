//! The Wayland side of the lock (spec § 1, § 2):
//! - one ext-session-lock-v1 lock, asked for at once;
//! - one lock surface per output, created as each output is announced (the compositor sends
//!   `locked` once the outputs show one; sway even says it before the client knows its outputs) and
//!   at once for an output plugged in later;
//! - a background of one 1x1 shm buffer, shared by every surface and stretched to the output by a
//!   `wp_viewport` (without `wp_viewporter`: one whole-output buffer per output, at most two, from one
//!   pool per surface, plan Decision 13);
//! - the clock, date and field on a small subsurface per output, centred, with an empty input region
//!   (the keyboard stays on the lock surface): its buffers are the content box's size, never the
//!   output's, at most two from one pool of that size.
//!
//! Nothing here unlocks but `auth_answer` (a guardrail counts it). A panic, an error, a signal, the
//! connection dying or the compositor ending the lock all leave the session locked.

use crate::auth::{Children, Expiry};
use crate::date::{self, Names};
use crate::field::{Action, Field};
use crate::layout;
use crate::log::write as log;
use crate::minute::{MinuteTimer, Tick};
use crate::screen::{Painter, View, fill_rows};
use crate::secret::wipe_bytes;
use crate::wire::{Decoder, Verdict};
use alpheus_common::theme::Rgb;
use alpheus_daemon::clock::{self, LocalTime};
use alpheus_daemon::deadline::DeadlineTimer;
use alpheus_daemon::keys::{Key, Mods, translate};
use alpheus_daemon::retired::Retired;
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction, RegistrationToken};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::delegate_noop;
use smithay_client_toolkit::reexports::client::globals::{GlobalList, registry_queue_init};
use smithay_client_toolkit::reexports::client::protocol::{wl_keyboard, wl_output, wl_seat, wl_shm, wl_subsurface, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::session_lock::{
    SessionLock, SessionLockHandler, SessionLockState, SessionLockSurface, SessionLockSurfaceConfigure,
};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::subcompositor::SubcompositorState;
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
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
    /// Both are held by the compositor: paint nothing, the next paint retries (never a third).
    Wait,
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
    if buffers.len() < MAX_BUFFERS { BufferPlan::Add } else { BufferPlan::Wait }
}

/// How the background is made (decided once from the globals the compositor offers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Background {
    /// One 1x1 bar_bg buffer per lock surface, stretched by a viewport. `content`: the
    /// subcompositor is there too, so a subsurface can carry the clock.
    Stretched { content: bool },
    /// One whole-output bar_bg buffer per output and no text: a lock that does not lock is worse
    /// than a heavy one (owner, 2026-12-03).
    WholeOutput,
}

pub fn background_plan(viewporter: bool, subcompositor: bool) -> Background {
    if viewporter { Background::Stretched { content: subcompositor } } else { Background::WholeOutput }
}

impl Background {
    /// The fixed log line for a missing global, if one is.
    pub fn notice(self) -> Option<&'static str> {
        match self {
            Background::Stretched { content: true } => None,
            Background::Stretched { content: false } => Some("wl_subcompositor missing: no clock"),
            Background::WholeOutput => Some("wp_viewporter missing: a full-size background"),
        }
    }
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
}

/// A 4-byte pool holding one opaque `rgb` pixel.
fn make_pixel(shm: &Shm, rgb: Rgb) -> Result<Pixel, String> {
    let mut pool = SlotPool::new(4, shm).map_err(|e| e.to_string())?;
    let (buffer, canvas) = pool.create_buffer(1, 1, 4, wl_shm::Format::Argb8888).map_err(|e| e.to_string())?;
    let Rgb(r, g, b) = rgb;
    // The slot is rounded up past the 4 bytes of the pixel.
    canvas.get_mut(..4).ok_or("the slot is shorter than a pixel")?.copy_from_slice(&[b, g, r, 0xff]);
    Ok(Pixel { _pool: pool, buffer })
}

struct LockSurface {
    output: wl_output::WlOutput,
    name: String,
    lock_surface: SessionLockSurface,
    /// Some when the background is stretched; destroyed before the surface (`Drop`).
    viewport: Option<WpViewport>,
    /// The clock and field; Some only with a viewport and a subcompositor.
    content: Option<Content>,
    /// The shared 1x1 buffer is attached (once per surface).
    attached: bool,
    /// The whole-output fallback's buffers only.
    pool: Option<SlotPool>,
    buffers: Vec<Painted>,
    /// Logical size of the last configure; (0, 0) before the first: nothing is committed until then.
    size: (u32, u32),
    scale: i32,
}

/// The subsurface carrying the clock, date and field: the content box's buffers only.
struct Content {
    surface: wl_surface::WlSurface,
    sub: wl_subsurface::WlSubsurface,
    pool: Option<SlotPool>,
    buffers: Vec<Painted>,
    /// A repaint found both buffers held by the compositor: retried after the next dispatch.
    stale: bool,
}

impl Drop for LockSurface {
    fn drop(&mut self) {
        // The subsurface, then its surface, before the lock surface goes.
        if let Some(content) = self.content.take() {
            content.sub.destroy();
            content.surface.destroy();
        }
        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }
    }
}

/// The one 1x1 bar_bg buffer every lock surface shows, from its own 4-byte pool.
struct Pixel {
    _pool: SlotPool,
    buffer: Buffer,
}

pub struct App {
    handle: LoopHandle<'static, App>,
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    shm: Shm,
    viewporter: Option<WpViewporter>,
    /// Bound for the content subsurface.
    subcompositor: Option<SubcompositorState>,
    background: Background,
    /// Made at the first stretched paint.
    pixel: Option<Pixel>,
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
        app.retry_stale();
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
        let viewporter = globals.bind::<WpViewporter, _, _>(qh, 1..=1, ()).ok();
        let subcompositor = SubcompositorState::bind(compositor.wl_compositor().clone(), globals, qh).ok();
        let background = background_plan(viewporter.is_some(), subcompositor.is_some());
        if let Some(line) = background.notice() {
            log(line);
        }
        let lock_state = SessionLockState::new(globals, qh);
        let lock = lock_state.lock(qh).map_err(|e| format!("the compositor offers no ext-session-lock-v1: {e}"))?;
        Ok(App {
            handle,
            registry: RegistryState::new(globals),
            outputs: OutputState::new(globals, qh),
            compositor,
            shm,
            viewporter,
            subcompositor,
            background,
            pixel: None,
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
        let viewport = match self.background {
            Background::Stretched { .. } => self.viewporter.as_ref().map(|v| v.get_viewport(lock_surface.wl_surface(), qh, ())),
            Background::WholeOutput => None,
        };
        let content = match (self.background, self.subcompositor.as_ref()) {
            (Background::Stretched { content: true }, Some(sub)) => {
                let (sub, surface) = sub.create_subsurface(lock_surface.wl_surface().clone(), qh);
                sub.set_desync();
                // Empty: no point of the clock takes a pointer event, so a click leaves the keyboard
                // where it is. Copied by the request, so the region may go at once.
                match Region::new(&self.compositor) {
                    Ok(region) => surface.set_input_region(Some(region.wl_region())),
                    Err(_) => log("no input region: the clock takes pointer events"),
                }
                Some(Content { surface, sub, pool: None, buffers: Vec::new(), stale: false })
            }
            _ => None,
        };
        log(&format!("covering {name}"));
        self.surfaces.push(LockSurface {
            output,
            name,
            lock_surface,
            viewport,
            content,
            attached: false,
            pool: None,
            buffers: Vec::new(),
            size: (0, 0),
            scale,
        });
    }

    fn surface_of(&self, wl: &wl_surface::WlSurface) -> Option<usize> {
        self.surfaces.iter().position(|s| s.lock_surface.wl_surface() == wl)
    }

    /// The output the field is on: the one whose lock surface has the keyboard, else the first.
    fn active(&self) -> Option<usize> {
        let focused = layout::focused(
            self.focus.as_ref(),
            self.surfaces.iter().map(|s| (s.lock_surface.wl_surface(), s.content.as_ref().map(|c| &c.surface))),
        );
        layout::active(focused, self.surfaces.len())
    }

    /// Shows surface `i`'s background: the shared pixel stretched to the output, or (no viewporter)
    /// a whole-output buffer.
    fn paint(&mut self, i: usize) {
        match self.background {
            Background::Stretched { .. } => self.stretch(i),
            Background::WholeOutput => self.paint_whole_output(i),
        }
    }

    /// The shared 1x1 buffer on surface `i`, its viewport at the output's size: a new configure
    /// (a new mode) stretches it again at once.
    fn stretch(&mut self, i: usize) {
        let App { surfaces, shm, painter, pixel, .. } = self;
        let Some(s) = surfaces.get_mut(i) else { return };
        let (w, h) = s.size;
        let Some(viewport) = s.viewport.as_ref() else { return };
        if w == 0 || h == 0 {
            return; // before the first configure: never commit (commit_before_first_ack)
        }
        if pixel.is_none() {
            match make_pixel(shm, painter.bar_bg()) {
                Ok(p) => *pixel = Some(p),
                Err(err) => {
                    log(&format!("{}: no background buffer: {err}", s.name));
                    return;
                }
            }
        }
        let Some(pixel) = pixel.as_ref() else { return };
        viewport.set_destination(w as i32, h as i32);
        let surface = s.lock_surface.wl_surface();
        if !s.attached {
            surface.attach(Some(pixel.buffer.wl_buffer()), 0, 0);
            surface.damage_buffer(0, 0, 1, 1);
            s.attached = true;
        }
        surface.commit();
    }

    /// The content box's physical size at `scale`, rounded up to a whole number of logical px (the
    /// compositor refuses a buffer that is not a multiple of its scale); None without fonts.
    fn box_at(painter: &mut Painter, scale: i32) -> Option<(u32, u32)> {
        let e = scale.max(1) as u32;
        painter.content_size(scale).map(|(w, h)| (w.next_multiple_of(e), h.next_multiple_of(e)))
    }

    /// Surface `i`'s content: centred (the position applies with the parent's next commit), painted
    /// whole into one of at most two buffers of the box's size, committed alone.
    fn paint_content(&mut self, i: usize) {
        let active = self.active();
        let App { surfaces, shm, painter, time, date, field, caps, .. } = self;
        let Some(s) = surfaces.get_mut(i) else { return };
        let (w, h) = s.size;
        let e = s.scale.max(1);
        let ue = e as u32;
        let Some(c) = s.content.as_mut() else { return };
        if w == 0 || h == 0 {
            return; // before the first configure: nothing to centre in
        }
        let Some(want) = Self::box_at(painter, e) else { return };
        // Never negative: a box larger than the output starts at the corner and is clipped.
        c.sub.set_position(layout::centred(w, want.0 / ue) as i32, layout::centred(h, want.1 / ue) as i32);
        if c.buffers.iter().any(|b| b.size != want) {
            // A new scale: the pool of the old size goes with its buffers.
            c.buffers.clear();
            c.pool = None;
        }
        let pool = match c.pool.as_mut() {
            Some(p) => p,
            None => match SlotPool::new(want.0 as usize * want.1 as usize * 4 * MAX_BUFFERS, shm) {
                Ok(p) => c.pool.insert(p),
                Err(err) => {
                    log(&format!("{}: no shm pool: {err}", s.name));
                    return;
                }
            },
        };
        let mut states = [((0, 0), false); MAX_BUFFERS];
        for (slot, b) in states.iter_mut().zip(&c.buffers) {
            *slot = (b.size, b.buffer.slot().has_active_buffers());
        }
        let index = match plan_buffer(states.get(..c.buffers.len().min(MAX_BUFFERS)).unwrap_or(&[]), want) {
            BufferPlan::Reuse(k) => k,
            BufferPlan::Wait => {
                c.stale = true;
                return;
            }
            BufferPlan::Add | BufferPlan::Restart => {
                match pool.create_buffer(want.0 as i32, want.1 as i32, want.0 as i32 * 4, wl_shm::Format::Argb8888) {
                    Ok((buffer, _)) => c.buffers.push(Painted { buffer, size: want }),
                    Err(err) => {
                        log(&format!("{}: no content buffer: {err}", s.name));
                        return;
                    }
                }
                c.buffers.len() - 1
            }
        };
        let Some(painted) = c.buffers.get_mut(index) else { return };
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
        painter.content(px, want.0, want.1, e, &view);
        c.surface.set_buffer_scale(e);
        c.surface.damage_buffer(0, 0, want.0 as i32, want.1 as i32);
        if painted.buffer.attach_to(&c.surface).is_err() {
            return;
        }
        c.stale = false;
        c.surface.commit();
    }

    /// Repaints what found both buffers held: after a dispatch, so the compositor's release (an event
    /// that wakes the loop) has been read. Nothing is stale at rest, so this costs a scan of the outputs.
    fn retry_stale(&mut self) {
        for i in 0..self.surfaces.len() {
            if self.surfaces[i].content.as_ref().is_some_and(|c| c.stale) {
                self.paint_content(i);
            }
        }
    }

    /// Without `wp_viewporter`: one bar_bg buffer the size of the output (physical px), at most
    /// `MAX_BUFFERS` from one pool. The only place a buffer is sized from the output.
    fn paint_whole_output(&mut self, i: usize) {
        let App { surfaces, shm, painter, .. } = self;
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
        // At most MAX_BUFFERS of them.
        let mut states = [((0, 0), false); MAX_BUFFERS];
        for (slot, b) in states.iter_mut().zip(&s.buffers) {
            *slot = (b.size, b.buffer.slot().has_active_buffers());
        }
        let index = match plan_buffer(states.get(..s.buffers.len().min(MAX_BUFFERS)).unwrap_or(&[]), (pw, ph)) {
            BufferPlan::Reuse(k) => k,
            BufferPlan::Wait => return,
            plan => {
                if plan == BufferPlan::Restart {
                    s.buffers.clear();
                }
                match pool.create_buffer(pw as i32, ph as i32, pw as i32 * 4, wl_shm::Format::Argb8888) {
                    Ok((buffer, _)) => s.buffers.push(Painted { buffer, size: (pw, ph) }),
                    Err(err) => {
                        log(&format!("{}: no buffer {pw}x{ph}: {err}", s.name));
                        return;
                    }
                }
                s.buffers.len() - 1
            }
        };
        let Some(painted) = s.buffers.get_mut(index) else { return };
        let Some(px) = painted.buffer.canvas(pool) else {
            log(&format!("{}: buffer unexpectedly busy", s.name));
            return;
        };
        fill_rows(px, pw, 0, ph, painter.bar_bg());
        let surface = s.lock_surface.wl_surface();
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, 0, pw as i32, ph as i32);
        if painted.buffer.attach_to(surface).is_err() {
            return;
        }
        surface.commit();
    }

    /// Everything again on surface `i`.
    fn refresh(&mut self, i: usize) {
        // Every full paint shows the time as it is now (a configure racing the minute, a resume).
        self.clock_now();
        self.paint_content(i);
        self.paint(i);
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
        // The content only: the background and the positions are unchanged.
        self.clock_now();
        for i in 0..self.surfaces.len() {
            self.paint_content(i);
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

    /// The active output's content (the whole box: one small buffer, no partial paint to track).
    fn repaint_field(&mut self) {
        if let Some(i) = self.active() {
            self.paint_content(i);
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

mod handlers;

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
                f.key(alpheus_daemon::keys::Key::Char(c), true);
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
    fn the_background_follows_the_globals_on_offer() {
        assert_eq!(background_plan(true, true), Background::Stretched { content: true });
        assert_eq!(background_plan(true, false), Background::Stretched { content: false });
        // Without the viewporter the lock is a whole-output buffer per output, and it still locks.
        assert_eq!(background_plan(false, true), Background::WholeOutput);
        assert_eq!(background_plan(false, false), Background::WholeOutput);
        assert_eq!(background_plan(true, true).notice(), None);
        assert_eq!(background_plan(true, false).notice(), Some("wl_subcompositor missing: no clock"));
        assert_eq!(background_plan(false, true).notice(), Some("wp_viewporter missing: a full-size background"));
    }

    #[test]
    fn buffers_are_reused_added_then_replaced() {
        let s = (100, 50);
        assert_eq!(plan_buffer(&[], s), BufferPlan::Add);
        assert_eq!(plan_buffer(&[(s, true)], s), BufferPlan::Add, "the shown one is held: a second");
        assert_eq!(plan_buffer(&[(s, true), (s, false)], s), BufferPlan::Reuse(1));
        assert_eq!(plan_buffer(&[(s, true), (s, true)], s), BufferPlan::Wait, "both held: wait, never a third");
        assert_eq!(plan_buffer(&[(s, false)], (200, 50)), BufferPlan::Restart, "a new size drops them all");
    }
}
