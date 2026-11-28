//! The surface's loop: the control center's `turn` (`alpheus-center`'s `run.rs`, the one the
//! terminal runs) over a calloop loop with the Wayland source. The wait for input is the loop's
//! dispatch, at most `TURN`; ratatui draws into `SurfaceBackend`, and the box is repainted and
//! committed only when that draw changed a cell or the window needs it (a configure, a scale).
//!
//! Closing is the terminal's `close`: queued requests sent, up to two seconds for a displays action,
//! an open trial reverted; then the window is dropped and the process ends.
//!
//! Never:
//! - decide anything about a tab: everything is in `App`, this file moves things between the App,
//!   the worker and the window;
//! - repaint a turn that changed nothing: the loop's wake-ups are the dispatch's, no more;
//! - start the terminal's guard thread (the compositor, not a hung-up terminal, is what this loop
//!   waits on);
//! - say anything but fixed words when it cannot start.
//!
//! See: docs/features/control-center.md.

use super::backend::SurfaceBackend;
use super::handover::{Handovers, Screen};
use super::window::{Input, ROW_HEIGHT, Window};
use crate::instance::{Owner, Request, serve};
use alpheus_center::app::action::Tab;
use alpheus_center::app::run::{
    CLOSE_WAIT, Flow, Front, Options, TOOL_TIMEOUT, backends_for, build_app, close, config_dir, open_preset, process_env, runtime_dir, turn,
};
use alpheus_center::app::worker;
use alpheus_center::app::{App, Overlay};
use alpheus_center::exec::SystemExecutor;
use alpheus_center::ui::{self, HitMap};
use alpheus_common::config::font::bar_font;
use alpheus_common::config::terminals::launcher_terminals;
use alpheus_common::shutdown::STOP_REQUESTED;
use alpheus_paint::fonts::Fonts;
use ratatui::Terminal;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction, RegistrationToken};
use std::cell::RefCell;
use std::io;
use std::os::fd::OwnedFd;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A turn's wait for input: the terminal's own.
pub const TURN: Duration = alpheus_center::app::run::TURN;

/// Esc with nothing left to go back from: on Home, no overlay, no search. The terminal's Esc does
/// nothing there (it is a window the user closes), the box has no other way out but `q`. Only a
/// fresh press closes: a held Esc that took the box back to Home must not close it with its next
/// repeat (the terminal keeps Home open for the same hold).
fn esc_closes(app: &App, key: &KeyEvent, repeat: bool) -> bool {
    !repeat
        && key.code == KeyCode::Esc
        && app.tab == Tab::Home
        && matches!(app.overlay, Overlay::None)
        && !app.search.editing
        && app.search.text.is_empty()
}

/// How long a turn waits for input. Hidden behind a tool's terminal nothing is polled: the socket,
/// the terminal's pidfd and the compositor wake the loop, no timer does, except while a display
/// trial counts down (its deadline must still fire the revert).
fn wait_for(hidden: bool, trial_open: bool) -> Option<Duration> {
    (!hidden || trial_open).then_some(TURN)
}

/// The window, its loop and the ratatui terminal over the surface's backend.
struct SurfaceFront {
    event_loop: EventLoop<'static, Window>,
    window: Window,
    terminal: Terminal<SurfaceBackend>,
    hits: HitMap,
    /// The requests of second starts, filled by the socket's source, answered after each dispatch.
    requests: Rc<RefCell<Vec<Request>>>,
    /// The tools that run in a terminal while the box is hidden.
    hand: Handovers,
    /// The loop's source on the running terminal's end, while there is one.
    watch: Option<RegistrationToken>,
    /// The lock and the socket of the one surface: dropped first when the close begins.
    owner: Option<Owner>,
}

/// What the hand-overs do to the window, borrowed from the front for one call.
struct Shell<'a> {
    window: &'a mut Window,
    terminal: &'a mut Terminal<SurfaceBackend>,
    handle: LoopHandle<'static, Window>,
    watch: &'a mut Option<RegistrationToken>,
}

impl Screen for Shell<'_> {
    fn hide(&mut self) {
        self.window.hide();
    }

    fn show(&mut self) {
        // A box that cannot be made again leaves the app running with nothing to see: the close
        // path takes it from there (the compositor's leave is not coming, nothing was shown).
        if self.window.show().is_err() {
            self.window.request_close();
            return;
        }
        let cells = self.window.cells();
        let backend = self.terminal.backend_mut();
        if (backend.buffer().area.width, backend.buffer().area.height) != cells {
            backend.resize(cells);
        }
    }

    fn watch(&mut self, fd: OwnedFd) {
        // Readable once the terminal has ended: the dispatch wakes, `tools` reads the end.
        let source = Generic::new(fd, Interest::READ, Mode::Level);
        *self.watch = self.handle.insert_source(source, |_, _, _| Ok(PostAction::Continue)).ok();
    }

    fn unwatch(&mut self) {
        if let Some(token) = self.watch.take() {
            self.handle.remove(token);
        }
    }
}

impl SurfaceFront {
    fn shell(&mut self) -> (Shell<'_>, &mut Handovers) {
        let shell =
            Shell { window: &mut self.window, terminal: &mut self.terminal, handle: self.event_loop.handle(), watch: &mut self.watch };
        (shell, &mut self.hand)
    }
}

impl Front for SurfaceFront {
    fn draw(&mut self, app: &App) -> io::Result<()> {
        if self.hand.hidden() {
            return Ok(()); // no window: nothing to draw into
        }
        if let Some(cells) = self.window.take_resized() {
            self.terminal.backend_mut().resize(cells);
        }
        self.terminal.draw(|f| self.hits = ui::render(f, app)).unwrap_or_else(|never| match never {});
        let changed = self.terminal.backend_mut().take_changed();
        self.window.paint(self.terminal.backend().buffer(), &app.theme, changed);
        Ok(())
    }

    /// A tool the app asks for runs in the configured terminal, the box hidden meanwhile; its end
    /// brings the box back.
    fn tools(&mut self, app: &mut App) -> io::Result<bool> {
        let (mut shell, hand) = self.shell();
        Ok(hand.tools(app, &mut shell, Instant::now()))
    }

    fn wait(&mut self, app: &mut App) -> io::Result<()> {
        self.event_loop.dispatch(wait_for(self.hand.hidden(), app.trial_open()), &mut self.window).map_err(io::Error::other)?;
        self.window.after_dispatch();
        let now = Instant::now();
        for input in self.window.drain_inputs() {
            match input {
                Input::Key(k, repeat) if esc_closes(app, &k, repeat) => app.should_quit = true,
                Input::Key(k, _) => app.on_key(k, now),
                Input::Mouse(m) => app.on_mouse(m, &self.hits, now),
            }
        }
        let asked = std::mem::take(&mut *self.requests.borrow_mut());
        let (mut shell, hand) = self.shell();
        for r in asked {
            hand.request(r, app, &mut shell, now);
        }
        if self.window.wants_close() {
            app.should_quit = true;
        }
        Ok(())
    }

    /// The single instance goes before anything else of the close: a start from now on is a new
    /// surface, not a request to this one.
    fn closing(&mut self) {
        self.owner = None;
    }
}

/// The socket of second starts as a source of the loop: each readable event is served until the
/// queue is empty (`serve`), the requests wait in `into` for the loop's next turn.
fn listen(event_loop: &EventLoop<'static, Window>, owner: &Owner, into: Rc<RefCell<Vec<Request>>>) -> io::Result<()> {
    // A duplicate of the listener: the owner keeps its own, and the flag (nonblocking) is shared.
    let source = Generic::new(owner.listener().try_clone()?, Interest::READ, Mode::Level);
    event_loop
        .handle()
        .insert_source(source, move |_, listener, _| {
            serve(listener, &mut into.borrow_mut());
            Ok(PostAction::Continue)
        })
        .map_err(|_| io::Error::other("no socket source"))?;
    Ok(())
}

/// Runs the control center as a layer-shell box until the user closes it or a stop signal arrives.
/// `owner` is the lock and socket of the one surface (`instance`), held until the close begins.
pub fn run_surface(options: Options, owner: Owner) -> io::Result<()> {
    // Before any thread: the stop signals are read on the loop (`stop`), not in a handler.
    let stop = super::stop::block()?;
    let dir = config_dir();
    let mut app = build_app(&dir, options.tab, Instant::now());
    if let Some(preset) = options.preset {
        open_preset(&mut app, preset);
    }
    let (terminals, terminal_warning) = launcher_terminals(&dir.join("launcher.toml"));
    if let Some(w) = terminal_warning {
        app.warn(w);
    }
    let (font, warning) = bar_font(&dir.join("bar.toml"));
    let (fonts, replaced) = Fonts::load(&font, ROW_HEIGHT).map_err(|_| io::Error::other("no usable monospace font"))?;
    for w in [warning, replaced].into_iter().flatten() {
        app.warn(w);
    }
    let event_loop = EventLoop::try_new().map_err(|_| io::Error::other("no event loop"))?;
    super::stop::install(&event_loop, &stop)?;
    let mut window = Window::connect(fonts, &event_loop).map_err(io::Error::other)?;
    window.show().map_err(io::Error::other)?;
    let Ok(terminal) = Terminal::new(SurfaceBackend::new(window.cells()));
    let exec = Arc::new(SystemExecutor::new(TOOL_TIMEOUT));
    let backends = backends_for(&app, exec.clone(), runtime_dir());
    let displays = backends.displays.clone();
    let (tx, rx) = worker::spawn_with(backends, process_env());
    let requests = Rc::new(RefCell::new(Vec::new()));
    listen(&event_loop, &owner, requests.clone())?;
    let hand = Handovers::new(terminals, exec.clone());
    let mut front = SurfaceFront { event_loop, window, terminal, hits: HitMap::default(), requests, hand, watch: None, owner: Some(owner) };
    let r = loop {
        match turn(&mut front, &mut app, &STOP_REQUESTED, &tx, &rx, &*displays) {
            Ok(Flow::Continue) => {}
            Ok(Flow::Done) => break Ok(()),
            Err(e) => {
                // The compositor went away or a dispatch failed: the close still runs.
                front.closing();
                close(&mut app, &tx, &rx, &*displays, CLOSE_WAIT);
                break Err(e);
            }
        }
    };
    exec.kill_running();
    front.window.shutdown();
    drop(front);
    r
}

#[cfg(test)]
mod tests;
