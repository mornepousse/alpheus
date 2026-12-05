//! The prompt program: reads one request on stdin, shows the card over a dimmed screen, talks to
//! polkit's helper and exits with what happened.
//!
//! One calloop loop: the Wayland connection, and the helper's descriptor while a session lives.
//! Nothing else wakes it. The password lives in the field's `Secret`; sctk hands each typed key
//! as a `String` for a moment, which is unavoidable.
//!
//! Never:
//! - log or `Debug` anything of the request or of what the helper says (`log` takes fixed words);
//! - read stdin without a bound (`read_request`);
//! - start a thread or a timer.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use std::io::Read;

use alpheus_common::polkit_request::{self, Request};
use alpheus_common::theme::Roles;
use alpheus_common::theme::mode_file::{read_mode, runtime_from};
use alpheus_common::theme::settings::resolve_dir;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::{Scrim, ScrimFill, keyboard_with_repeat};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, FrameCallbackData};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction, RegistrationToken};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::delegate_noop;
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::protocol::{wl_keyboard, wl_output, wl_seat, wl_shm, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};

use crate::card::{self, COLUMNS, FAILED, UNAVAILABLE};
use crate::conversation::{Conversation, Event};
use crate::draw;
use crate::field::{Action, Echo, Field, Key, Notice};
use crate::helper::HelperSession;
use crate::helper_protocol::HelperLine;
use crate::identities::{self, System};
use crate::log::log;
use crate::style::ROW_HEIGHT;
pub use crate::style::font_config;

pub const EXIT_AUTHENTICATED: i32 = 0;
pub const EXIT_CANCELLED: i32 = 1;
pub const EXIT_FAILED: i32 = 2;
/// The most stdin is read for: far above the largest request `encode` writes.
pub const MAX_STDIN: usize = 64 * 1024;
/// The layer namespace of the card and its scrims.
const NAMESPACE: &str = "alpheus-polkit";

/// The request on `r`, at most `MAX_STDIN` bytes read; None when it is longer or does not decode.
pub fn read_request(r: &mut impl Read) -> Option<Request> {
    let mut bytes = Vec::new();
    r.take(MAX_STDIN as u64 + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > MAX_STDIN {
        return None;
    }
    polkit_request::decode(&bytes).ok()
}

/// What a key means to the card: Return and keypad Enter, Escape, Tab (and Shift-Tab), BackSpace,
/// else the first character it typed.
pub fn key_of(sym: Keysym, utf8: Option<&str>) -> Option<Key> {
    match sym {
        Keysym::Return | Keysym::KP_Enter => Some(Key::Enter),
        Keysym::Escape => Some(Key::Escape),
        Keysym::Tab | Keysym::ISO_Left_Tab => Some(Key::Tab),
        Keysym::BackSpace => Some(Key::Backspace),
        _ => utf8.and_then(|t| t.chars().next()).map(Key::Text),
    }
}

struct App {
    registry: RegistryState,
    outputs: OutputState,
    seats: SeatState,
    shm: Shm,
    compositor: CompositorState,
    layers: LayerShell,
    handle: LoopHandle<'static, App>,
    qh: QueueHandle<App>,
    fonts: Fonts,
    roles: Roles,
    pool: SlotPool,
    buffers: Vec<Buffer>,
    scrims: Vec<Scrim>,
    card: Option<LayerSurface>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    scale: i32,
    size: (u32, u32),
    configured: bool,
    /// The compositor has presented the card (a frame callback came back): only then does it ask
    /// for the keyboard and take keys. Under a lock nothing is presented until the unlock.
    presented: bool,
    /// The buffer size on screen, once a draw has committed one; a configure at that size only
    /// needs a commit.
    drawn: Option<(u32, u32)>,
    request: Request,
    users: Vec<String>,
    chosen: usize,
    field: Field,
    conv: Conversation,
    /// The source of the current session's descriptor.
    token: Option<RegistrationToken>,
    /// PAM sent its own error line in this attempt: it is shown instead of `FAILED`.
    pam_error: bool,
    exit: Option<i32>,
}

impl App {
    fn view_rows(&self) -> Vec<Vec<card::Span>> {
        let view = card::View {
            message: &self.request.message,
            users: &self.users,
            chosen: self.chosen,
            notice: self.field.notice_ref(),
            field: self.field.view(),
        };
        card::rows(&view, COLUMNS)
    }

    fn card_size(&mut self) -> (u32, u32) {
        let rows = self.view_rows().len();
        draw::card_size(&mut self.fonts, rows, self.scale)
    }

    fn draw(&mut self) {
        if !self.configured {
            return;
        }
        let rows = self.view_rows();
        let (w, h) = (self.size.0 * self.scale as u32, self.size.1 * self.scale as u32);
        // Buffers the compositor has let go of are dropped; the one on screen is still held.
        self.buffers.retain(|b| b.slot().has_active_buffers());
        let Some(card) = &self.card else { return };
        let Ok((buffer, px)) = self.pool.create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888) else {
            log("no shared buffer");
            return;
        };
        draw::paint(&mut self.fonts, &self.roles, &rows, px, w, h, self.scale);
        let surface = card.wl_surface();
        surface.set_buffer_scale(self.scale);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffer.attach_to(surface).is_ok() {
            // Asked with the commit that carries a buffer: the callback that hands the card the
            // keys comes only for a frame that was drawn.
            if !self.presented {
                surface.frame(&self.qh, FrameCallbackData(surface.clone()));
            }
            card.commit();
            self.buffers.push(buffer);
            self.drawn = Some((w, h));
        }
    }

    fn set_scale(&mut self, scale: i32) {
        let scale = scale.max(1);
        if scale == self.scale {
            return;
        }
        self.scale = scale;
        let size = self.card_size();
        if size != self.size {
            self.size = size;
            if let Some(card) = &self.card {
                card.set_size(size.0, size.1);
                card.commit();
            }
        } else {
            self.draw();
        }
    }

    /// Closes the current helper session, if any, and its source.
    fn stop_session(&mut self) {
        if let Some(token) = self.token.take() {
            self.handle.remove(token);
        }
        self.conv.end();
    }

    fn unavailable(&mut self) {
        self.field.notice(Notice::Error(UNAVAILABLE.to_string()));
    }

    /// A fresh conversation with the helper for the chosen user.
    fn start_session(&mut self) {
        self.stop_session();
        self.field.reset();
        self.pam_error = false;
        let Ok(session) = HelperSession::open(&self.request.helper, &self.users[self.chosen], &self.request.cookie) else {
            return self.unavailable();
        };
        let Ok(fd) = session.read_fd().try_clone_to_owned() else {
            return self.unavailable();
        };
        let generation = self.conv.begin(session);
        let source = Generic::new(fd, Interest::READ, Mode::Level);
        let inserted = self.handle.insert_source(source, move |_, _, app: &mut App| {
            Ok(if app.on_helper(generation) { PostAction::Continue } else { PostAction::Remove })
        });
        match inserted {
            Ok(token) => self.token = Some(token),
            Err(_) => {
                self.conv.end();
                self.unavailable();
            }
        }
    }

    /// The helper of `generation` spoke. False when that source is to go: its session ended, or it
    /// is no longer the current one.
    fn on_helper(&mut self, generation: u64) -> bool {
        let event = self.conv.read(generation);
        if matches!(event, Event::Stale) {
            return false;
        }
        self.conv.reap();
        let (lines, ended, restart) = match event {
            Event::Open(lines) => (lines, false, false),
            Event::Authenticated(lines) => (lines, true, false),
            Event::Failed { lines, restart } => (lines, true, restart),
            Event::Stale => return false,
        };
        // The session is already released: this source goes by returning false below, so its
        // token is forgotten now and a restart registers its own.
        if ended {
            self.token = None;
        }
        for line in lines {
            match line {
                HelperLine::EchoOff(text) => self.field.ask(text, Echo::Hidden),
                HelperLine::EchoOn(text) => self.field.ask(text, Echo::Visible),
                HelperLine::Info(text) => self.field.notice(Notice::Info(text)),
                HelperLine::Error(text) => {
                    self.field.notice(Notice::Error(text));
                    self.pam_error = true;
                }
                HelperLine::Success => self.exit = Some(EXIT_AUTHENTICATED),
                HelperLine::Failure => {
                    if !self.pam_error {
                        self.field.notice(Notice::Error(FAILED.to_string()));
                    }
                    self.field.reset();
                }
            }
        }
        // A helper that never asked would only fail again at once: wait for Enter.
        if restart {
            self.start_session();
        }
        self.draw();
        !ended
    }

    fn on_key(&mut self, event: &KeyEvent) {
        let Some(key) = key_of(event.keysym, event.utf8.as_deref()) else { return };
        self.conv.reap();
        if self.exit.is_some() || !self.presented {
            return;
        }
        // No session (the helper was unreachable or failed without asking): Enter tries again.
        if !self.conv.is_live() && matches!(key, Key::Enter) {
            self.field.clear_notice();
            self.start_session();
            return self.draw();
        }
        match self.field.key(key, self.users.len()) {
            Action::None => {}
            Action::Redraw => self.draw(),
            Action::Cancel => self.exit = Some(EXIT_CANCELLED),
            Action::NextUser => {
                self.chosen = (self.chosen + 1) % self.users.len();
                self.field.clear_notice();
                self.start_session();
                self.draw();
            }
            Action::Submit => {
                self.field.clear_notice();
                let sent = self.conv.respond(self.field.secret());
                match sent {
                    Ok(()) => self.field.submitted(),
                    Err(_) => {
                        self.stop_session();
                        self.field.reset();
                        self.unavailable();
                    }
                }
                self.draw();
            }
        }
    }

    fn output_scale(&self) -> i32 {
        self.outputs.outputs().filter_map(|o| self.outputs.info(&o)).map(|i| i.scale_factor).max().unwrap_or(1).max(1)
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, factor: i32) {
        if self.card.as_ref().is_some_and(|c| c.wl_surface() == surface) {
            self.set_scale(factor);
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        // Drawn: now the card asks for the keyboard; sway re-arranges its layers on the commit and
        // focuses it. sway focuses an exclusive overlay even under ext-session-lock, so asking any
        // earlier would take the keys from the lock screen.
        if let Some(card) = self.card.as_ref().filter(|c| c.wl_surface() == surface && !self.presented) {
            card.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
            card.commit();
            self.presented = true;
        }
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if self.card.as_ref() == Some(layer) {
            self.exit = Some(EXIT_CANCELLED);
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
            if self.drawn == Some(size) {
                card.commit();
                return;
            }
            self.draw();
        } else if let Some(i) = self.scrims.iter().position(|s| s.layer == *layer) {
            let App { scrims, pool, .. } = self;
            if scrims[i].show(pool, configure.new_size).is_err() {
                log("no shared buffer");
            }
        }
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if capability != Capability::Keyboard || self.keyboard.is_some() {
            return;
        }
        let repeat = Box::new(|app: &mut App, _: &wl_keyboard::WlKeyboard, event: KeyEvent| app.on_key(&event));
        match keyboard_with_repeat(&mut self.seats, qh, &seat, self.handle.clone(), repeat) {
            Ok(k) => self.keyboard = Some(k),
            Err(_) => log("no keyboard"),
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard {
            self.keyboard = None;
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for App {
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
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.on_key(&event);
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.on_key(&event);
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

delegate_dispatch2!(App);
// wp_viewporter and wp_viewport have no events.
delegate_noop!(App: ignore WpViewporter);
delegate_noop!(App: ignore WpViewport);
delegate_registry!(App);

/// Shows the card for `request` and returns the exit status (`EXIT_*`).
pub fn run(request: Request) -> i32 {
    // SAFETY: nothing else runs yet; cosmic-text parses fonts with rayon, one thread is enough.
    unsafe { std::env::set_var("RAYON_NUM_THREADS", "1") };
    // SAFETY: plain getuid.
    let me = unsafe { libc::getuid() };
    let Some(users) = identities::users(&request.identities, &System, me) else {
        log("no usable identity");
        return EXIT_CANCELLED;
    };
    let config = alpheus_common::paths::config_dir();
    let (_, resolved) = resolve_dir(&config, || Some(read_mode(runtime_from(|k| std::env::var_os(k)).as_deref())));
    let Ok((fonts, _)) = Fonts::load(&font_config(&config), ROW_HEIGHT) else {
        log("no font");
        return EXIT_FAILED;
    };
    let Ok(conn) = Connection::connect_to_env() else {
        log("no Wayland session");
        return EXIT_FAILED;
    };
    let Ok((globals, mut queue)) = registry_queue_init::<App>(&conn) else {
        log("no Wayland registry");
        return EXIT_FAILED;
    };
    let qh = queue.handle();
    let Ok(mut event_loop) = EventLoop::<App>::try_new() else {
        log("no event loop");
        return EXIT_FAILED;
    };
    let handle = event_loop.handle();
    let (Ok(compositor), Ok(layers), Ok(shm)) =
        (CompositorState::bind(&globals, &qh), LayerShell::bind(&globals, &qh), Shm::bind(&globals, &qh))
    else {
        log("no layer shell");
        return EXIT_FAILED;
    };
    let viewporter = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok();
    let Ok(pool) = SlotPool::new(64 * 1024, &shm) else {
        log("no shared buffer");
        return EXIT_FAILED;
    };
    let mut app = App {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        seats: SeatState::new(&globals, &qh),
        shm,
        compositor,
        layers,
        handle: handle.clone(),
        qh: qh.clone(),
        fonts,
        roles: resolved.roles,
        pool,
        buffers: Vec::new(),
        scrims: Vec::new(),
        card: None,
        keyboard: None,
        scale: 1,
        size: (0, 0),
        configured: false,
        presented: false,
        drawn: None,
        request,
        users,
        chosen: 0,
        field: Field::new(),
        conv: Conversation::default(),
        token: None,
        pam_error: false,
        exit: None,
    };
    // Outputs and the seat are announced during these two round trips.
    for _ in 0..2 {
        if queue.roundtrip(&mut app).is_err() {
            log("Wayland lost");
            return EXIT_FAILED;
        }
    }
    app.scale = app.output_scale();
    // The scrims first: within a layer, surfaces stack by creation order, so the card ends on top.
    let outputs: Vec<_> = app.outputs.outputs().collect();
    for output in outputs {
        let scrim = Scrim::with(&app.compositor, &app.layers, viewporter.as_ref(), output, &qh, NAMESPACE, ScrimFill::Dim);
        app.scrims.extend(scrim);
    }
    app.size = app.card_size();
    let surface = app.compositor.create_surface(&qh);
    let card = app.layers.create_layer_surface(&qh, surface, Layer::Overlay, Some(NAMESPACE), None);
    card.set_size(app.size.0, app.size.1);
    // No keyboard until the card is presented (`frame`): see decisions.md.
    card.set_keyboard_interactivity(KeyboardInteractivity::None);
    card.commit();
    app.card = Some(card);
    app.start_session();
    if WaylandSource::new(conn.clone(), queue).insert(handle).is_err() {
        log("no Wayland source");
        return EXIT_FAILED;
    }
    while app.exit.is_none() {
        if event_loop.dispatch(None, &mut app).is_err() {
            log("event loop failed");
            return EXIT_FAILED;
        }
    }
    app.stop_session();
    app.conv.reap();
    app.exit.unwrap_or(EXIT_FAILED)
}

#[cfg(test)]
mod tests;
