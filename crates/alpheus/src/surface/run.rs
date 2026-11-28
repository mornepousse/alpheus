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
use super::window::{Input, ROW_HEIGHT, Window};
use crate::instance::Owner;
use crate::mode::Cli;
use alpheus_center::app::action::Tab;
use alpheus_center::app::run::{
    CLOSE_WAIT, Flow, Front, TOOL_TIMEOUT, backends_for, build_app, close, config_dir, open_preset, process_env, runtime_dir, turn,
};
use alpheus_center::app::worker;
use alpheus_center::app::{App, Overlay};
use alpheus_center::exec::SystemExecutor;
use alpheus_center::ui::{self, HitMap};
use alpheus_common::config::font::bar_font;
use alpheus_common::shutdown::{STOP_REQUESTED, install_signals};
use alpheus_paint::fonts::Fonts;
use ratatui::Terminal;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use smithay_client_toolkit::reexports::calloop::EventLoop;
use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A turn's wait for input: the terminal's own.
pub const TURN: Duration = alpheus_center::app::run::TURN;

/// Esc with nothing left to go back from: on Home, no overlay, no search. The terminal's Esc does
/// nothing there (it is a window the user closes), the box has no other way out but `q`.
fn esc_closes(app: &App, key: &KeyEvent) -> bool {
    key.code == KeyCode::Esc
        && app.tab == Tab::Home
        && matches!(app.overlay, Overlay::None)
        && !app.search.editing
        && app.search.text.is_empty()
}

/// The window, its loop and the ratatui terminal over the surface's backend.
struct SurfaceFront {
    event_loop: EventLoop<'static, Window>,
    window: Window,
    terminal: Terminal<SurfaceBackend>,
    hits: HitMap,
}

impl Front for SurfaceFront {
    fn draw(&mut self, app: &App) -> io::Result<()> {
        if let Some(cells) = self.window.take_resized() {
            self.terminal.backend_mut().resize(cells);
        }
        self.terminal.draw(|f| self.hits = ui::render(f, app)).unwrap_or_else(|never| match never {});
        let changed = self.terminal.backend_mut().take_changed();
        self.window.paint(self.terminal.backend().buffer(), &app.theme, changed);
        Ok(())
    }

    /// No external tool on the surface yet: the app's requests for one wait.
    fn tools(&mut self, _: &mut App) -> io::Result<bool> {
        Ok(false)
    }

    fn wait(&mut self, app: &mut App) -> io::Result<()> {
        self.event_loop.dispatch(Some(TURN), &mut self.window).map_err(io::Error::other)?;
        self.window.after_dispatch();
        let now = Instant::now();
        for input in self.window.drain_inputs() {
            match input {
                Input::Key(k) if esc_closes(app, &k) => app.should_quit = true,
                Input::Key(k) => app.on_key(k, now),
                Input::Mouse(m) => app.on_mouse(m, &self.hits, now),
            }
        }
        if self.window.wants_close() {
            app.should_quit = true;
        }
        Ok(())
    }
}

/// Runs the control center as a layer-shell box until the user closes it or a stop signal arrives.
/// `owner` is the lock and socket of the one surface (`instance`), held until the process ends.
pub fn run_surface(cli: Cli, owner: Owner) -> io::Result<()> {
    let _owner = owner;
    install_signals()?;
    let dir = config_dir();
    let mut app = build_app(&dir, cli.options.tab, Instant::now());
    if let Some(preset) = cli.options.preset {
        open_preset(&mut app, preset);
    }
    let (font, warning) = bar_font(&dir.join("bar.toml"));
    let (fonts, replaced) = Fonts::load(&font, ROW_HEIGHT).map_err(|_| io::Error::other("no usable monospace font"))?;
    for w in [warning, replaced].into_iter().flatten() {
        app.warn(w);
    }
    let event_loop = EventLoop::try_new().map_err(|_| io::Error::other("no event loop"))?;
    let mut window = Window::connect(fonts, &event_loop).map_err(io::Error::other)?;
    window.show().map_err(io::Error::other)?;
    let Ok(terminal) = Terminal::new(SurfaceBackend::new(window.cells()));
    let exec = Arc::new(SystemExecutor::new(TOOL_TIMEOUT));
    let backends = backends_for(&app, exec.clone(), runtime_dir());
    let displays = backends.displays.clone();
    let (tx, rx) = worker::spawn_with(backends, process_env());
    let mut front = SurfaceFront { event_loop, window, terminal, hits: HitMap::default() };
    let r = loop {
        match turn(&mut front, &mut app, &STOP_REQUESTED, &tx, &rx, &*displays) {
            Ok(Flow::Continue) => {}
            Ok(Flow::Done) => break Ok(()),
            Err(e) => {
                // The compositor went away or a dispatch failed: the close still runs.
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
