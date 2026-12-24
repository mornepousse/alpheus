//! The card on screen: the Wayland half every prompt shares. A dimming scrim on each output, the
//! card centred over them with the keyboard to itself, the keys decoded and handed to a `Driver`,
//! which says what the card shows and what a key does.
//!
//! One calloop loop: the Wayland connection, and the sources a driver adds on `event_loop.handle()`
//! (a helper's descriptor, a bus, a turn). Nothing else wakes it: no thread, no timer of its own
//! (SCTK's key repeat runs only while a key is held). A hidden card keeps the connection and costs
//! no surface.
//!
//! Never:
//! - log anything but fixed words (`log` takes a `&'static str`);
//! - read a key's text past its first character (`key_of`); the password is the field's;
//! - ask for the keyboard, or hand a key to the driver, before the compositor has presented the card
//!   (a frame callback since it was mapped): a compositor may focus a card it hides under a lock,
//!   and the lock screen would lose its keys (`docs/decisions.md`).
//!
//! See: docs/features/keyring-prompt.md.

use std::path::Path;
use std::time::{Duration, Instant};

use alpheus_common::theme::Roles;
use alpheus_common::theme::mode_file::{read_mode, runtime_from};
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::resolve_dir;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::repeat::keyboard_with_repeat;
use alpheus_paint::overlay::scrim::Scrim;
use alpheus_paint::overlay::scrim_fill::ScrimFill;
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, FrameCallbackData};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::delegate_noop;
use smithay_client_toolkit::reexports::client::globals::{GlobalList, registry_queue_init};
use smithay_client_toolkit::reexports::client::protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, EventQueue, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers};
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};

use crate::card::{self, Body, COLUMNS, View};
use crate::draw;
use crate::field::{Action, Field, Key};
use crate::log::log;
use crate::style::{ROW_HEIGHT, font_config};

/// What `run` returns when the loop itself fails.
pub const EXIT_FAILED: i32 = 2;

/// What sits under the notice, without the field it borrows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    Field,
    Confirm,
    Picture,
}

/// The kind of card a view is: the body without what it borrows.
pub fn kind_of(body: &Body) -> BodyKind {
    match body {
        Body::Field(_) => BodyKind::Field,
        Body::Confirm => BodyKind::Confirm,
        Body::Picture(_) => BodyKind::Picture,
    }
}

/// What the shell does after a driver answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Stay,
    Redraw,
    Hide,
    Exit(i32),
}

/// The program behind a card: what it shows and what its keys do.
pub trait Driver: 'static {
    /// What the card shows now, lent from the driver and the field; called on every redraw.
    fn view<'a>(&'a self, field: &'a Field) -> View<'a>;
    /// A key's meaning, already decoded by the field; returns what the shell does next. A
    /// compositor closing the card comes as `Action::Cancel`.
    fn action(&mut self, action: Action, field: &mut Field) -> Next;
    /// A key before the field reads it; `Some` keeps it from the field (the polkit prompt's Enter
    /// with no helper session left starts one).
    fn key(&mut self, key: &Key, field: &mut Field) -> Option<Next> {
        let _ = (key, field);
        None
    }
    /// Whether a press of the pointer means something to the driver; the shell binds the seat's
    /// pointer only when it does.
    fn clicks(&self) -> bool {
        false
    }
    /// A button pressed on the card or a scrim.
    fn click(&mut self) -> Next {
        Next::Stay
    }
}

/// Why no card can be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// No compositor to talk to.
    NoDisplay,
    /// The compositor lacks what the card needs (layer shell, shared memory), or the card could
    /// not be set up on it (font, loop, buffer pool).
    MissingGlobal,
}

/// Zeroes our copy of what a key typed once it is read. sctk built it and keeps its own copy until
/// the next key (decisions.md, "The typed text passes through sctk"): this wipes ours only.
fn wipe_text(text: &mut Option<String>) {
    if let Some(s) = text {
        // SAFETY: zero bytes are valid UTF-8, so the String stays well formed.
        crate::secret::wipe_bytes(unsafe { s.as_bytes_mut() });
    }
}

/// What a key means to the card: Return and keypad Enter, Escape, Tab (and Shift-Tab), BackSpace,
/// Ctrl+U (the control character U+0015), else the first character it typed.
pub fn key_of(sym: Keysym, utf8: Option<&str>) -> Option<Key> {
    match sym {
        Keysym::Return | Keysym::KP_Enter => Some(Key::Enter),
        Keysym::Escape => Some(Key::Escape),
        Keysym::Tab | Keysym::ISO_Left_Tab => Some(Key::Tab),
        Keysym::BackSpace => Some(Key::Backspace),
        _ if utf8.is_some_and(|t| t.starts_with('\u{15}')) => Some(Key::ClearLine),
        _ => utf8.and_then(|t| t.chars().next()).map(Key::Text),
    }
}

/// What `key` means on a card of `kind`: a confirmation answers Enter and Escape and takes nothing
/// else (no text reaches the buffer); a picture card closes on Enter, Escape and `q`; a field card
/// hands it to the field.
pub fn action_of(kind: BodyKind, key: Key, field: &mut Field, users: usize) -> Action {
    match (kind, key) {
        (BodyKind::Confirm | BodyKind::Picture, Key::Enter) => Action::Submit,
        (BodyKind::Confirm | BodyKind::Picture, Key::Escape) | (BodyKind::Picture, Key::Text('q')) => Action::Cancel,
        (BodyKind::Confirm | BodyKind::Picture, _) => Action::None,
        (BodyKind::Field, key) => field.key(key, users),
    }
}

/// How long a confirmation card must have had the keyboard before its Enter answers (the power
/// menu's `CONFIRM_AFTER`, docs/decisions.md): the Enter of a command typed in another window,
/// landing as the card takes the keyboard, must not allow what the card asks.
pub const ARM_DELAY: Duration = Duration::from_millis(400);

/// Whether `key` is held back: on a confirmation card Enter answers only as a fresh press (never a
/// repeat, which may belong to a press begun inside the delay) at least `ARM_DELAY` after the card
/// took the keyboard (`since`). Escape and the other cards are never held back.
fn held_back(kind: BodyKind, key: &Key, repeat: bool, since: Option<Instant>, now: Instant) -> bool {
    kind == BodyKind::Confirm && matches!(key, Key::Enter) && (repeat || since.is_none_or(|t| now.saturating_duration_since(t) < ARM_DELAY))
}

pub struct Shell<D: Driver> {
    pub driver: D,
    pub field: Field,
    namespace: &'static str,
    registry: RegistryState,
    outputs: OutputState,
    seats: SeatState,
    shm: Shm,
    compositor: CompositorState,
    layers: LayerShell,
    viewporter: Option<WpViewporter>,
    qh: QueueHandle<Shell<D>>,
    handle: LoopHandle<'static, Shell<D>>,
    fonts: Fonts,
    roles: Roles,
    pool: SlotPool,
    buffers: Vec<Buffer>,
    scrims: Vec<Scrim>,
    card: Option<LayerSurface>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    scale: i32,
    size: (u32, u32),
    configured: bool,
    /// The compositor has presented the card since it was mapped (a frame callback came back).
    presented: bool,
    /// When the card took the keyboard (or was asked again while it had it); `ARM_DELAY` counts from here.
    focused_at: Option<Instant>,
    /// The last draw failed (no shared buffer): `run` draws again before it waits, then after each
    /// event while it keeps failing; a card that never drew would never get its frame callback, and
    /// so never the keys.
    stale: bool,
    /// The buffer size on screen, once a draw has committed one; a configure at that size only
    /// needs a commit.
    drawn: Option<(u32, u32)>,
    exit: Option<i32>,
}

impl<D: Driver> Shell<D> {
    /// Maps a dimming scrim on every output and the card over them; the card takes the keyboard to
    /// itself once the compositor has presented it (`frame`).
    pub fn show(&mut self) {
        if self.shown() {
            return;
        }
        self.scale = self.output_scale();
        // The scrims first: within a layer, surfaces stack by creation order, so the card ends on top.
        let outputs: Vec<_> = self.outputs.outputs().collect();
        for output in outputs {
            let scrim =
                Scrim::with(&self.compositor, &self.layers, self.viewporter.as_ref(), output, &self.qh, self.namespace, ScrimFill::Dim);
            self.scrims.extend(scrim);
        }
        let mut rows = self.rows();
        let picture = self.picture_size();
        self.size = draw::card_size(&mut self.fonts, rows.len(), picture, self.scale);
        card::wipe_rows(&mut rows);
        let surface = self.compositor.create_surface(&self.qh);
        let card = self.layers.create_layer_surface(&self.qh, surface, Layer::Overlay, Some(self.namespace), None);
        card.set_size(self.size.0, self.size.1);
        card.set_keyboard_interactivity(KeyboardInteractivity::None);
        card.commit();
        self.card = Some(card);
        self.presented = false;
        self.focused_at = None;
    }

    /// A new question on a card that already has the keyboard: its Enter counts from now, so the
    /// Enter that answered the last one cannot answer this one.
    pub fn rearm(&mut self) {
        self.focused_at = Some(Instant::now());
    }

    /// Unmaps the card and its scrims; the Wayland connection stays for the next `show`.
    pub fn hide(&mut self) {
        self.card = None;
        self.focused_at = None;
        self.scrims.clear();
        self.buffers.clear();
        self.configured = false;
        self.stale = false;
        self.drawn = None;
    }

    /// Paints the card again from the driver's view; a card that needs another size asks for it and
    /// paints on the compositor's answer. The rows are built once for both.
    pub fn redraw(&mut self) {
        let mut rows = self.rows();
        let picture = self.picture_size();
        let size = draw::card_size(&mut self.fonts, rows.len(), picture, self.scale);
        if size != self.size {
            self.size = size;
            if let Some(card) = &self.card {
                card.set_size(size.0, size.1);
                card.commit();
            }
        } else {
            self.draw(&rows);
        }
        card::wipe_rows(&mut rows);
    }

    /// The side, in modules, of the picture the driver shows now.
    fn picture_size(&self) -> Option<u16> {
        match self.driver.view(&self.field).body {
            Body::Picture(card::PictureView { picture, .. }) => picture.map(|p| p.size()),
            _ => None,
        }
    }

    /// Ends `run` with `code` once the current dispatch returns.
    pub fn exit(&mut self, code: i32) {
        self.exit = Some(code);
    }

    pub fn shown(&self) -> bool {
        self.card.is_some()
    }

    /// Does what a driver answered.
    pub fn apply(&mut self, next: Next) {
        match next {
            Next::Stay => {}
            Next::Redraw => self.redraw(),
            Next::Hide => self.hide(),
            Next::Exit(code) => self.exit(code),
        }
    }

    fn rows(&self) -> Vec<Vec<card::Span>> {
        card::rows(&self.driver.view(&self.field), COLUMNS)
    }

    fn draw(&mut self, rows: &[Vec<card::Span>]) {
        if !self.configured {
            return;
        }
        let (w, h) = (self.size.0 * self.scale as u32, self.size.1 * self.scale as u32);
        // Buffers the compositor has let go of are dropped; the one on screen is still held.
        self.buffers.retain(|b| b.slot().has_active_buffers());
        let Some(card) = &self.card else { return };
        let Ok((buffer, px)) = self.pool.create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888) else {
            log("no shared buffer");
            self.stale = true;
            return;
        };
        let view = self.driver.view(&self.field);
        let picture = match (&view.body, card::picture_after(&view)) {
            (Body::Picture(card::PictureView { picture: Some(p), .. }), Some(at)) => Some((*p, at)),
            _ => None,
        };
        draw::paint(&mut self.fonts, &self.roles, rows, picture, px, w, h, self.scale);
        let surface = card.wl_surface();
        surface.set_buffer_scale(self.scale);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffer.attach_to(surface).is_err() {
            self.stale = true;
            return;
        }
        // Asked with the commit that carries a buffer: the callback that hands the card the keys
        // comes only for a frame that was drawn.
        if !self.presented {
            surface.frame(&self.qh, FrameCallbackData(surface.clone()));
        }
        card.commit();
        self.buffers.push(buffer);
        self.drawn = Some((w, h));
    }

    fn set_scale(&mut self, scale: i32) {
        let scale = scale.max(1);
        if scale == self.scale {
            return;
        }
        self.scale = scale;
        self.redraw();
    }

    /// Hands a key to `on_key`, then wipes the text it typed.
    fn take_key(&mut self, mut event: KeyEvent, repeat: bool) {
        self.on_key(&event, repeat);
        wipe_text(&mut event.utf8);
    }

    fn on_key(&mut self, event: &KeyEvent, repeat: bool) {
        let Some(key) = key_of(event.keysym, event.utf8.as_deref()) else { return };
        if self.exit.is_some() || !self.shown() || !self.presented {
            return;
        }
        if let Some(next) = self.driver.key(&key, &mut self.field) {
            return self.apply(next);
        }
        let (kind, users) = {
            let view = self.driver.view(&self.field);
            (kind_of(&view.body), view.users.len())
        };
        if held_back(kind, &key, repeat, self.focused_at, Instant::now()) {
            return;
        }
        let action = action_of(kind, key, &mut self.field, users);
        let next = self.driver.action(action, &mut self.field);
        self.apply(next);
    }

    fn output_scale(&self) -> i32 {
        self.outputs.outputs().filter_map(|o| self.outputs.info(&o)).map(|i| i.scale_factor).max().unwrap_or(1).max(1)
    }
}

impl<D: Driver> CompositorHandler for Shell<D> {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, factor: i32) {
        if self.card.as_ref().is_some_and(|c| c.wl_surface() == surface) {
            self.set_scale(factor);
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        // Drawn: now the card asks for the keyboard; sway re-arranges its layers on the commit and
        // focuses it. Under a lock nothing is drawn, so the lock keeps the keys until the unlock.
        if let Some(card) = self.card.as_ref().filter(|c| c.wl_surface() == surface && !self.presented) {
            card.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
            card.commit();
            self.presented = true;
        }
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl<D: Driver> OutputHandler for Shell<D> {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl<D: Driver> LayerShellHandler for Shell<D> {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if self.card.as_ref() == Some(layer) {
            let next = self.driver.action(Action::Cancel, &mut self.field);
            self.apply(next);
        } else {
            self.scrims.retain(|s| s.layer != *layer);
        }
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, configure: LayerSurfaceConfigure, _: u32) {
        if let Some(card) = self.card.as_ref().filter(|c| *c == layer) {
            self.configured = true;
            // Taking the keyboard brings a second configure at the same size: the buffer on screen
            // is still right, and drawing again would allocate a second one while sway holds it.
            let size = (self.size.0 * self.scale as u32, self.size.1 * self.scale as u32);
            if self.drawn == Some(size) && !self.stale {
                card.commit();
                return;
            }
            let mut rows = self.rows();
            self.draw(&rows);
            card::wipe_rows(&mut rows);
        } else if let Some(i) = self.scrims.iter().position(|s| s.layer == *layer) {
            let Shell { scrims, pool, .. } = self;
            if scrims[i].show(pool, configure.new_size).is_err() {
                log("no shared buffer");
            }
        }
    }
}

impl<D: Driver> SeatHandler for Shell<D> {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Pointer && self.driver.clicks() && self.pointer.is_none() {
            match self.seats.get_pointer(qh, &seat) {
                Ok(p) => self.pointer = Some(p),
                Err(_) => log("no pointer"),
            }
            return;
        }
        if capability != Capability::Keyboard || self.keyboard.is_some() {
            return;
        }
        let repeat = Box::new(|shell: &mut Shell<D>, _: &wl_keyboard::WlKeyboard, event: KeyEvent| shell.take_key(event, true));
        match keyboard_with_repeat(&mut self.seats, qh, &seat, self.handle.clone(), repeat) {
            Ok(k) => self.keyboard = Some(k),
            Err(_) => log("no keyboard"),
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        match capability {
            Capability::Keyboard => self.keyboard = None,
            Capability::Pointer => self.pointer = None,
            _ => {}
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl<D: Driver> KeyboardHandler for Shell<D> {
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
        self.focused_at = Some(Instant::now());
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.take_key(event, false);
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.take_key(event, true);
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
    }
}

impl<D: Driver> PointerHandler for Shell<D> {
    /// A button pressed: the pointer is bound only when the driver listens to clicks, and the only
    /// surfaces it can enter are the card and the scrims, so any press is a click on one of them.
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for event in events {
            if matches!(event.kind, PointerEventKind::Press { .. }) && self.exit.is_none() && self.shown() {
                let next = self.driver.click();
                self.apply(next);
            }
        }
    }
}

impl<D: Driver> ShmHandler for Shell<D> {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl<D: Driver> ProvidesRegistryState for Shell<D> {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

delegate_dispatch2!(@<D: Driver> Shell<D>);
// wp_viewporter and wp_viewport have no events.
delegate_noop!(@<D: Driver> Shell<D>: ignore WpViewporter);
delegate_noop!(@<D: Driver> Shell<D>: ignore WpViewport);
delegate_registry!(@<D: Driver> Shell<D>);

/// Outputs and the seat are announced during two round trips.
fn announce<D: Driver>(queue: &mut EventQueue<Shell<D>>, shell: &mut Shell<D>) -> Result<(), Unavailable> {
    for _ in 0..2 {
        if queue.roundtrip(shell).is_err() {
            log("Wayland lost");
            return Err(Unavailable::NoDisplay);
        }
    }
    Ok(())
}

/// The card's fonts and colours, read from the user's configuration; `Unavailable` when no font loads.
fn load_style() -> Result<(Fonts, Roles), Unavailable> {
    let config = alpheus_common::paths::config_dir();
    let runtime = runtime_from(|k| std::env::var_os(k));
    let roles = roles_in(&config, &alpheus_common::paths::state_dir(), runtime.as_deref());
    let Ok((fonts, _)) = Fonts::load(&font_config(&config), ROW_HEIGHT) else {
        log("no font");
        return Err(Unavailable::MissingGlobal);
    };
    Ok((fonts, roles))
}

/// The card's colours: theme.toml of `config` with the settings file's saved theme keys (from
/// `state`) over it, the mode from the daemon's file under `runtime` in mode auto.
fn roles_in(config: &Path, state: &Path, runtime: Option<&Path>) -> Roles {
    let saved = ThemeSaved::read(state);
    resolve_dir(config, &saved, || Some(read_mode(runtime))).1.roles
}

/// The compositor, layer shell and shared memory globals; `Unavailable` when one is missing.
fn bind_shell<D: Driver>(globals: &GlobalList, qh: &QueueHandle<Shell<D>>) -> Result<(CompositorState, LayerShell, Shm), Unavailable> {
    let (Ok(compositor), Ok(layers), Ok(shm)) = (CompositorState::bind(globals, qh), LayerShell::bind(globals, qh), Shm::bind(globals, qh))
    else {
        log("no layer shell");
        return Err(Unavailable::MissingGlobal);
    };
    Ok((compositor, layers, shm))
}

/// The connection, the theme and the font, and a loop with the Wayland source in it; nothing on
/// screen until `show`. Outputs and the seat are known when it returns. cosmic-text parses fonts
/// with rayon: each program's `main` sets `RAYON_NUM_THREADS=1` before any thread starts (this
/// library never calls `set_var`, which is unsound beside another thread, and a driver may connect
/// late, beside a turn's waiter).
pub fn connect<D: Driver>(driver: D, namespace: &'static str) -> Result<(EventLoop<'static, Shell<D>>, Shell<D>), Unavailable> {
    let (fonts, roles) = load_style()?;
    let Ok(conn) = Connection::connect_to_env() else {
        log("no Wayland session");
        return Err(Unavailable::NoDisplay);
    };
    let Ok((globals, mut queue)) = registry_queue_init::<Shell<D>>(&conn) else {
        log("no Wayland registry");
        return Err(Unavailable::NoDisplay);
    };
    let qh = queue.handle();
    let Ok(event_loop) = EventLoop::<Shell<D>>::try_new() else {
        log("no event loop");
        return Err(Unavailable::MissingGlobal);
    };
    let handle = event_loop.handle();
    let (compositor, layers, shm) = bind_shell(&globals, &qh)?;
    let viewporter = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok();
    let Ok(pool) = SlotPool::new(64 * 1024, &shm) else {
        log("no shared buffer");
        return Err(Unavailable::MissingGlobal);
    };
    let mut shell = Shell {
        driver,
        field: Field::new(),
        namespace,
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        seats: SeatState::new(&globals, &qh),
        shm,
        compositor,
        layers,
        viewporter,
        qh,
        handle: handle.clone(),
        fonts,
        roles,
        pool,
        buffers: Vec::new(),
        scrims: Vec::new(),
        card: None,
        keyboard: None,
        pointer: None,
        scale: 1,
        size: (0, 0),
        configured: false,
        presented: false,
        focused_at: None,
        stale: false,
        drawn: None,
        exit: None,
    };
    announce(&mut queue, &mut shell)?;
    if WaylandSource::new(conn, queue).insert(handle).is_err() {
        log("no Wayland source");
        return Err(Unavailable::MissingGlobal);
    }
    Ok((event_loop, shell))
}

/// Dispatches until something calls `exit`, and returns its code (`EXIT_FAILED` if the loop fails).
/// The driver is dropped before the loop, so its `Drop` still reaches its sources.
pub fn run<D: Driver>(mut event_loop: EventLoop<'static, Shell<D>>, mut shell: Shell<D>) -> i32 {
    let code = loop {
        if let Some(code) = shell.exit {
            break code;
        }
        if std::mem::take(&mut shell.stale) {
            shell.redraw();
        }
        if event_loop.dispatch(None, &mut shell).is_err() {
            log("event loop failed");
            break EXIT_FAILED;
        }
    };
    drop(shell);
    drop(event_loop);
    code
}

#[cfg(test)]
mod tests;
