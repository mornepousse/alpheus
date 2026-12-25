//! The terminal front: ratatui's drawing and crossterm's input in the control center's own window.
//! It also opens the external tools and the system units there.
//!
//! Never: draw or decide anything itself; `turn` and `App` do.
//!
//! See: docs/features/control-center.md.

use super::{control, launcher, process_env};
use crate::app::center::App;
use crate::app::center::run::flow::TURN;
use crate::app::center::run::front::Front;
use crate::run::tools::crossterm_screen::CrosstermScreen;
use crate::run::tools::hand_over;
use crate::ui;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event};
use std::io;
use std::time::Instant;

/// The terminal: ratatui's, crossterm's input, and the external tools in its own window.
pub(super) struct TerminalFront<'a> {
    pub(super) terminal: &'a mut DefaultTerminal,
    pub(super) hits: ui::hit_map::HitMap,
    /// The daemon's control socket and busy lock, for a managed window.
    pub(super) control: Option<control::Control>,
}

impl Front for TerminalFront<'_> {
    fn draw(&mut self, app: &App) -> io::Result<()> {
        self.terminal.draw(|f| self.hits = ui::render::render(f, app))?;
        Ok(())
    }

    fn tools(&mut self, app: &mut App) -> io::Result<bool> {
        if let Some(ext) = app.take_external() {
            let argv = app.external_argv(ext);
            // The `while_busy` wrapping and the launcher passed here (`launcher`, not a bare
            // `ProcessLauncher::new(None)`) are not covered by a test: they need this real front.
            let r =
                control::while_busy(self.control.as_ref(), || hand_over::open(&mut CrosstermScreen, &mut launcher(&process_env()), &argv));
            self.terminal.clear()?;
            app.external_done(ext, r, Instant::now());
            return Ok(true);
        }
        if let Some(job) = app.take_system_unit() {
            // In the TUI's own window, never through the executor: systemd asks for the password
            // on the terminal it is given.
            let argv = App::system_unit_argv(&job);
            let intro = App::system_unit_intro(&job);
            // Same: the `while_busy` wrapping and the launcher passed here are not covered by a test.
            let r = control::while_busy(self.control.as_ref(), || {
                hand_over::open_noticed(&mut CrosstermScreen, &mut launcher(&process_env()), &argv, &intro)
            });
            self.terminal.clear()?;
            app.system_unit_done(&job, r, Instant::now());
            return Ok(true);
        }
        if let Some(f) = app.take_foreground() {
            // Same: the `while_busy` wrapping and the launcher passed here are not covered by a test.
            let r = control::while_busy(self.control.as_ref(), || match &f.intro {
                Some(intro) => hand_over::open_noticed(&mut CrosstermScreen, &mut launcher(&process_env()), &f.argv, intro),
                None => hand_over::open(&mut CrosstermScreen, &mut launcher(&process_env()), &f.argv),
            });
            self.terminal.clear()?;
            app.foreground_done(&f, r, Instant::now());
            return Ok(true);
        }
        Ok(false)
    }

    fn wait(&mut self, app: &mut App) -> io::Result<()> {
        if event::poll(TURN)? {
            let now = Instant::now();
            match event::read()? {
                Event::Key(k) => app.on_key(k, now),
                Event::Mouse(m) => app.on_mouse(m, &self.hits, now),
                Event::FocusGained => app.on_focus(true),
                Event::FocusLost => app.on_focus(false),
                _ => {} // resize: redrawn on the next turn
            }
        }
        if let Some(c) = &self.control {
            c.serve(app, Instant::now());
        }
        Ok(())
    }
}
