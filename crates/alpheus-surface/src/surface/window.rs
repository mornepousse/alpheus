//! The Wayland side of the surface, kept thin: one centred `Overlay` layer surface with exclusive
//! keyboard focus (the box), one transparent scrim per output to catch a click outside, a keyboard
//! with repeat, a pointer, and buffers from a pool of its own. It decides nothing about the
//! control center: keys and clicks become the crossterm events `App` reads (`input`), and the
//! cells ratatui drew become pixels (`backend::paint`) when the loop asks.
//!
//! The box is sized once per open on the output it is placed on, `CELLS` cells where the output
//! has room (`geometry`); a scale or mode change on that output, or a size the compositor imposes,
//! re-fits it and repaints, as the launcher does. Everything lives in `Open`, dropped whole when
//! the box goes: nothing of it stays.
//!
//! Never:
//! - read the environment or run a command: the loop gives it everything;
//! - close the box because the keyboard focus left it (another exclusive layer opening over it):
//!   the terminal window stays open when unfocused, and so does the box;
//! - keep a timer or a thread: the repeat of a held key is SCTK's calloop timer, armed while a key
//!   is down, and the loop's own turn does the rest;
//! - log or say anything but fixed words (no output name, no seat, no error text).
//!
//! See: docs/features/control-center.md, docs/superpowers/specs/2026-11-28-control-center-surface-design.md.

use super::backend::paint;
use super::colors::border;
use super::geometry::{BoxGeometry, cell_at, geometry};
use super::input::{Mods, Pointer, key_event, mouse_event};
use alpheus_center::theme::Theme;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::{
    FALLBACK_OUTPUT_SIZE, Redraw, Scrim, adds_scrim, keyboard_with_repeat, plan_configure, plan_redraw, pool_size,
};
use ratatui::buffer::Buffer as Cells;
use ratatui::crossterm::event::{KeyEvent, MouseEvent};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::delegate_noop;
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{KeyEvent as SeatKey, KeyboardHandler, Keysym, Modifiers, RawModifiers};
use smithay_client_toolkit::seat::pointer::{
    AxisScroll, CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer,
};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
use std::sync::Arc;

pub const NAMESPACE: &str = "alpheus-center";
pub const SCRIM_NAMESPACE: &str = "alpheus-center-scrim";
/// The height of a row, logical px: the bar's default (`bar.toml`'s `height`), the box's own
/// setting being the cells it is made of.
pub const ROW_HEIGHT: u32 = 22;
/// A wheel notch in `AxisScroll::absolute` (what a touchpad adds up to one step).
const NOTCH: f64 = 10.0;

/// What the window hands the loop: an event for `App`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// A key press; true for an auto-repeat of a held key (`esc_closes` ignores those).
    Key(KeyEvent, bool),
    Mouse(MouseEvent),
}

/// The open box: dropped whole when it closes (scrims, then the box, then the buffers, then the pool).
struct Open {
    scrims: Vec<Scrim>,
    layer: LayerSurface,
    buffers: Vec<(Buffer, u32, u32)>,
    pool: SlotPool,
    geometry: BoxGeometry,
    /// The output the box was sized for, and its logical size.
    output: Option<wl_output::WlOutput>,
    output_size: (u32, u32),
    /// The size the compositor imposed, if it differs from the one asked.
    imposed: Option<(u32, u32)>,
    /// The scale the box is painted at (the surface's, as SCTK reports it).
    scale: i32,
    configured: bool,
    /// The buffer on screen is not the box as it should be: painted at the next draw that can.
    dirty: bool,
    /// The cell count moved: the loop resizes its ratatui buffer.
    resized: bool,
}

pub struct Window {
    registry: RegistryState,
    outputs: OutputState,
    seats: SeatState,
    shm: Shm,
    compositor: CompositorState,
    layers: LayerShell,
    viewporter: Option<WpViewporter>,
    qh: QueueHandle<Window>,
    handle: LoopHandle<'static, Window>,
    seat: Option<wl_seat::WlSeat>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    /// Released keyboards still held elsewhere (`retire`).
    retired: Vec<wl_keyboard::WlKeyboard>,
    pointer: Option<ThemedPointer>,
    mods: Mods,
    /// Wheel notches received and not yet given out.
    wheel: f64,
    /// A button is down on the box: motion is a drag until it is released.
    held: bool,
    last_cell: Option<(u16, u16)>,
    fonts: Fonts,
    open: Option<Open>,
    inputs: Vec<Input>,
    /// A click outside, or the compositor closing the box: the app is asked to quit.
    leave: bool,
}

impl Window {
    /// Connects to the compositor and binds what the box needs; the Wayland source is inserted on
    /// `event_loop`. Errors are fixed words.
    pub fn connect(fonts: Fonts, event_loop: &EventLoop<'static, Window>) -> Result<Window, &'static str> {
        let conn = Connection::connect_to_env().map_err(|_| "no Wayland session")?;
        let (globals, mut queue) = registry_queue_init::<Window>(&conn).map_err(|_| "no Wayland registry")?;
        let qh = queue.handle();
        let mut window = Window {
            registry: RegistryState::new(&globals),
            outputs: OutputState::new(&globals, &qh),
            seats: SeatState::new(&globals, &qh),
            shm: Shm::bind(&globals, &qh).map_err(|_| "no wl_shm")?,
            compositor: CompositorState::bind(&globals, &qh).map_err(|_| "no wl_compositor")?,
            layers: LayerShell::bind(&globals, &qh).map_err(|_| "no layer-shell")?,
            viewporter: globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok(),
            qh,
            handle: event_loop.handle(),
            seat: None,
            keyboard: None,
            retired: Vec::new(),
            pointer: None,
            mods: Mods::default(),
            wheel: 0.0,
            held: false,
            last_cell: None,
            fonts,
            open: None,
            inputs: Vec::new(),
            leave: false,
        };
        // The outputs' and the seat's first events (the output's size comes in the second round).
        for _ in 0..2 {
            queue.roundtrip(&mut window).map_err(|_| "Wayland round trip failed")?;
        }
        WaylandSource::new(conn, queue).insert(event_loop.handle()).map_err(|_| "Wayland source refused")?;
        Ok(window)
    }

    /// Opens the box: centred on the compositor's choice of output, sized on the first one (a
    /// configure that differs is obeyed), a scrim on every output, exclusive keyboard.
    pub fn show(&mut self) -> Result<(), &'static str> {
        if self.open.is_some() {
            return Ok(());
        }
        let output = self.outputs.outputs().next();
        let info = output.as_ref().and_then(|o| self.outputs.info(o));
        let scale = info.as_ref().map_or(1, |i| i.scale_factor).max(1);
        let output_size = info.and_then(|i| i.logical_size).map_or(FALLBACK_OUTPUT_SIZE, |(w, h)| (w.max(1) as u32, h.max(1) as u32));
        let g = geometry(&mut self.fonts, output_size, scale);
        let bytes = (g.size.0 * scale as u32) as usize * (g.size.1 * scale as u32) as usize * 4;
        let outputs: Vec<_> = self.outputs.outputs().collect();
        let pool = SlotPool::new(pool_size(bytes, outputs.len()).max(4096), &self.shm).map_err(|_| "no shared buffer")?;
        // The scrims before the box: within one layer the compositor stacks by creation order, and
        // the box must end up over them or a click on it would reach a scrim.
        let scrims = outputs
            .into_iter()
            .filter_map(|o| Scrim::new(&self.compositor, &self.layers, self.viewporter.as_ref(), o, &self.qh, SCRIM_NAMESPACE))
            .collect();
        let surface = self.compositor.create_surface(&self.qh);
        let layer = self.layers.create_layer_surface(&self.qh, surface, Layer::Overlay, Some(NAMESPACE), None);
        layer.set_size(g.size.0, g.size.1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.commit();
        self.open = Some(Open {
            scrims,
            layer,
            buffers: Vec::new(),
            pool,
            geometry: g,
            output,
            output_size,
            imposed: None,
            scale,
            configured: false,
            dirty: true,
            resized: false,
        });
        self.leave = false;
        Ok(())
    }

    /// Takes the box off the screen (scrims, box, buffers, pool) and keeps what `show` needs to
    /// bring it back: the devices, the fonts, the outputs. Whatever the user was doing with the
    /// pointer is over.
    pub fn hide(&mut self) {
        self.open = None;
        self.held = false;
        self.leave = false;
        self.wheel = 0.0;
        self.last_cell = None;
    }

    /// The box's size in cells (what ratatui draws into).
    pub fn cells(&self) -> (u16, u16) {
        self.open.as_ref().map_or(super::geometry::CELLS, |o| o.geometry.cells)
    }

    /// The new cell count if it changed since the last call.
    pub fn take_resized(&mut self) -> Option<(u16, u16)> {
        let open = self.open.as_mut()?;
        std::mem::take(&mut open.resized).then_some(open.geometry.cells)
    }

    /// The events received since the last call, for the app.
    pub fn drain_inputs(&mut self) -> std::vec::Drain<'_, Input> {
        self.inputs.drain(..)
    }

    /// The box cannot be shown: the loop quits the app.
    pub fn request_close(&mut self) {
        self.leave = true;
    }

    /// A click outside, or the compositor closed the box: the loop quits the app.
    pub fn wants_close(&self) -> bool {
        self.leave
    }

    /// The box repainted from `cells` when `changed` says ratatui's buffer did, or when the box
    /// itself needs it (a configure, a scale, a size): nothing is painted otherwise. Not configured
    /// yet, or both buffers still held by the compositor: left for the next turn.
    pub fn paint(&mut self, cells: &Cells, theme: &Theme, changed: bool) {
        let Window { open, fonts, .. } = self;
        let Some(open) = open.as_mut() else { return };
        open.dirty |= changed;
        if !open.dirty || !open.configured {
            return;
        }
        let e = open.scale.max(1);
        let (w, h) = (open.geometry.size.0 * e as u32, open.geometry.size.1 * e as u32);
        let Some(used) = pick_buffer(&mut open.buffers, &mut open.pool, w, h) else { return };
        let Some(px) = open.buffers[used].0.canvas(&mut open.pool) else { return };
        paint(fonts, cells, theme, border(theme), &open.geometry, px);
        let surface = open.layer.wl_surface();
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if open.buffers[used].0.attach_to(surface).is_err() {
            return;
        }
        open.layer.commit();
        open.dirty = false;
    }

    fn key(&mut self, e: SeatKey, repeat: bool) {
        if let Some(k) = key_event(e.keysym, e.utf8.as_deref(), self.mods) {
            self.inputs.push(Input::Key(k, repeat));
        }
    }

    /// The geometry the box has now, after the output's size, the scale or an imposed size moved.
    fn refit(&mut self) {
        let Window { open, fonts, .. } = self;
        let Some(open) = open.as_mut() else { return };
        let g = fitted(fonts, open);
        let wanted = g.size;
        open.resized |= g.cells != open.geometry.cells;
        let current = open.geometry.size;
        open.geometry = g;
        match plan_redraw(current, wanted, open.configured) {
            Redraw::Wait => {}
            Redraw::Resize(w, h) => {
                // The compositor's configure for this size comes before the next paint.
                open.configured = false;
                open.layer.set_size(w, h);
                open.layer.commit();
            }
            Redraw::Draw => open.dirty = true,
        }
    }

    fn pointer_event(&mut self, conn: &Connection, ev: &PointerEvent) {
        let Some(open) = self.open.as_ref() else { return };
        let on_box = open.layer.wl_surface() == &ev.surface;
        if !on_box && !open.scrims.iter().any(|s| s.layer.wl_surface() == &ev.surface) {
            return;
        }
        let at = if on_box { cell_at(ev.position.0, ev.position.1, &open.geometry) } else { None };
        match &ev.kind {
            PointerEventKind::Enter { .. } => {
                if let Some(p) = &self.pointer {
                    let _ = p.set_cursor(conn, CursorIcon::Default);
                }
            }
            PointerEventKind::Leave { .. } => self.wheel = 0.0,
            PointerEventKind::Press { .. } if !on_box => self.leave = true,
            PointerEventKind::Press { button, .. } => {
                if let Some(cell) = at {
                    self.held = true;
                    self.last_cell = Some(cell);
                    self.mouse(Pointer::Press(*button), cell);
                }
            }
            PointerEventKind::Release { button, .. } => {
                // The release of a drag that ended outside the cells goes to the last cell it was over.
                let cell = at.or(self.last_cell).filter(|_| on_box);
                self.held = false;
                if let Some(cell) = cell {
                    self.mouse(Pointer::Release(*button), cell);
                }
            }
            PointerEventKind::Motion { .. } if on_box && self.held => {
                if let Some(cell) = at.or(self.last_cell) {
                    self.last_cell = Some(cell);
                    self.mouse(Pointer::Motion, cell);
                }
            }
            PointerEventKind::Axis { vertical, .. } if on_box => {
                let steps = self.wheel_steps(vertical);
                if let (Some(cell), true) = (at.or(self.last_cell), steps != 0) {
                    self.mouse(Pointer::Wheel(steps), cell);
                }
            }
            _ => {}
        }
        if let Some(cell) = at {
            self.last_cell = Some(cell);
        }
    }

    fn mouse(&mut self, p: Pointer, cell: (u16, u16)) {
        if let Some(m) = mouse_event(p, cell, self.mods) {
            self.inputs.push(Input::Mouse(m));
        }
    }

    /// Whole wheel steps in `v`, positive down: discrete or high-resolution notches as they come,
    /// a touchpad's pixels added up to `NOTCH` each.
    fn wheel_steps(&mut self, v: &AxisScroll) -> i32 {
        if v.stop {
            self.wheel = 0.0;
        }
        self.wheel += if v.discrete != 0 {
            f64::from(v.discrete)
        } else if v.value120 != 0 {
            f64::from(v.value120) / 120.0
        } else {
            v.absolute / NOTCH
        };
        let steps = self.wheel.trunc();
        self.wheel -= steps;
        steps as i32
    }

    /// Releases `k` and keeps it until no one else holds it: wayland-backend drops its own reference
    /// when it reads the compositor's `delete_id`, inside calloop's dispatch, and the last one dropped
    /// there would remove SCTK's repeat token from the loop while calloop borrows it ("RefCell already
    /// borrowed", then an abort). The same rule, and the same drain, as the bar's keyboard
    /// (`alpheus-daemon`'s `retired.rs` has the story and the tests). Before version 3 there is no
    /// release: the backend keeps the object to the end.
    fn retire(&mut self, k: wl_keyboard::WlKeyboard) {
        if k.version() >= 3 {
            k.release();
            self.retired.push(k);
        }
    }

    /// Called once after each `dispatch` returns, never inside it: drops the released keyboards no one
    /// else holds, which makes that drop the last one, outside calloop's borrow.
    pub fn after_dispatch(&mut self) {
        self.retired.retain(|k| k.object_data().is_some_and(|d| Arc::strong_count(d) > 1));
    }

    /// The box and the devices go: the keyboard is retired (the loop drops what is left with the window).
    pub fn shutdown(&mut self) {
        self.open = None;
        self.pointer = None;
        if let Some(k) = self.keyboard.take() {
            self.retire(k);
        }
    }

    fn bind_keyboard(&mut self, seat: &wl_seat::WlSeat) {
        if self.keyboard.is_some() {
            return;
        }
        let repeat = Box::new(|w: &mut Window, _: &wl_keyboard::WlKeyboard, e: SeatKey| w.key(e, true));
        if let Ok(k) = keyboard_with_repeat(&mut self.seats, &self.qh, seat, self.handle.clone(), repeat) {
            self.keyboard = Some(k);
        }
    }
}

/// The box's geometry given where it is: the compositor's imposed size when there is one (the
/// cells that fit inside it), else the output's.
fn fitted(fonts: &mut Fonts, open: &Open) -> BoxGeometry {
    match open.imposed {
        Some(size) => BoxGeometry { size, ..geometry(fonts, size, open.scale) },
        None => geometry(fonts, open.output_size, open.scale),
    }
}

/// Which of `buffers` to paint a `w` × `h` physical frame into: a free one of that size, a new one
/// while there are fewer than two, none while the compositor holds both (the loop tries again next
/// turn, so a burst of redraws never grows the pool). A size change drops them all.
fn pick_buffer(buffers: &mut Vec<(Buffer, u32, u32)>, pool: &mut SlotPool, w: u32, h: u32) -> Option<usize> {
    if buffers.iter().any(|(_, bw, bh)| (*bw, *bh) != (w, h)) {
        buffers.clear();
    }
    if let Some(i) = buffers.iter().position(|(b, ..)| !b.slot().has_active_buffers()) {
        return Some(i);
    }
    if buffers.len() >= 2 {
        return None;
    }
    let (buffer, _) = pool.create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888).ok()?;
    buffers.push((buffer, w, h));
    Some(buffers.len() - 1)
}

impl CompositorHandler for Window {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, f: i32) {
        let Some(open) = self.open.as_mut().filter(|o| o.layer.wl_surface() == surface) else { return };
        if open.scale != f.max(1) {
            open.scale = f.max(1);
            self.refit();
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, output: &wl_output::WlOutput) {
        // The compositor placed the box on this output: it is the one the geometry follows.
        let size = self.outputs.info(output).and_then(|i| i.logical_size);
        let Some(open) = self.open.as_mut().filter(|o| o.layer.wl_surface() == surface) else { return };
        open.output = Some(output.clone());
        if let Some((w, h)) = size {
            open.output_size = (w.max(1) as u32, h.max(1) as u32);
        }
        self.refit();
    }
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for Window {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        // A screen plugged in while the box is open gets a scrim too.
        if !adds_scrim(self.open.is_some(), self.viewporter.is_some()) {
            return;
        }
        let scrim = Scrim::new(&self.compositor, &self.layers, self.viewporter.as_ref(), output, qh, SCRIM_NAMESPACE);
        if let (Some(open), Some(scrim)) = (self.open.as_mut(), scrim) {
            open.scrims.push(scrim);
        }
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        // A mode change on the box's output: same cells, fitted again.
        let size = self.outputs.info(&output).and_then(|i| i.logical_size);
        let Some(open) = self.open.as_mut().filter(|o| o.output.as_ref() == Some(&output)) else { return };
        let Some((w, h)) = size else { return };
        if open.output_size != (w.max(1) as u32, h.max(1) as u32) {
            open.output_size = (w.max(1) as u32, h.max(1) as u32);
            self.refit();
        }
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        // The box's own output going away closes the box itself (the compositor's `closed`).
        if let Some(open) = self.open.as_mut() {
            open.scrims.retain(|s| s.output != output);
        }
    }
}

impl LayerShellHandler for Window {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        let Some(open) = self.open.as_mut() else { return };
        if open.layer.wl_surface() == layer.wl_surface() {
            self.leave = true;
        } else {
            open.scrims.retain(|s| s.layer.wl_surface() != layer.wl_surface());
        }
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
        let Window { open, fonts, .. } = self;
        let Some(open) = open.as_mut() else { return };
        if open.layer.wl_surface() == layer.wl_surface() {
            if let Some(imposed) = plan_configure(open.geometry.size, c.new_size) {
                // The compositor chose another size (the box was sized for the first output and
                // placed on a smaller one): obey it, the cells refitted inside, never painted past it.
                open.imposed = Some(imposed);
                let g = fitted(fonts, open);
                open.resized |= g.cells != open.geometry.cells;
                open.geometry = g;
            }
            open.configured = true;
            open.dirty = true;
            return;
        }
        let Open { scrims, pool, .. } = open;
        if let Some(s) = scrims.iter_mut().find(|s| s.layer.wl_surface() == layer.wl_surface()) {
            // A scrim that cannot get its buffer only fails to catch a click: nothing to say.
            let _ = s.show(pool, c.new_size);
        }
    }
}

impl SeatHandler for Window {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.seat.is_none() {
            self.seat = Some(seat);
        }
    }

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, c: Capability) {
        match c {
            Capability::Keyboard => self.bind_keyboard(&seat),
            Capability::Pointer if self.pointer.is_none() => {
                let surface = self.compositor.create_surface(qh);
                if let Ok(p) = self.seats.get_pointer_with_theme::<_, ()>(qh, &seat, self.shm.wl_shm(), surface, ThemeSpec::default()) {
                    self.pointer = Some(p);
                }
            }
            _ => {}
        }
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, c: Capability) {
        match c {
            Capability::Keyboard => {
                if let Some(k) = self.keyboard.take() {
                    self.retire(k);
                }
            }
            Capability::Pointer => self.pointer = None,
            _ => {}
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.seat.as_ref() == Some(&seat) {
            self.seat = None;
            self.pointer = None;
            if let Some(k) = self.keyboard.take() {
                self.retire(k);
            }
        }
    }
}

impl KeyboardHandler for Window {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }

    /// Losing the focus does not close the box (module doc).
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}

    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: SeatKey) {
        self.key(event, false);
    }

    /// A repeat is another press, as crossterm reports it (compositor-side repeats, wl_keyboard v10;
    /// SCTK's own go through the callback given at bind time, to `key` as well).
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: SeatKey) {
        self.key(event, true);
    }

    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: SeatKey) {}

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
        self.mods = Mods { ctrl: m.ctrl, alt: m.alt, shift: m.shift };
    }
}

impl PointerHandler for Window {
    fn pointer_frame(&mut self, conn: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for ev in events {
            self.pointer_event(conn, ev);
        }
    }
}

impl ShmHandler for Window {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Window {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

delegate_dispatch2!(Window);
// wp_viewporter and wp_viewport have no events.
delegate_noop!(Window: ignore WpViewporter);
delegate_noop!(Window: ignore WpViewport);
delegate_registry!(Window);
