//! The tools a tab cannot run in the box (a mixer, a network or Bluetooth screen, a unit's
//! `systemctl`): they run in the user's terminal, the one the launcher uses (`launcher.toml`'s
//! `terminal` and `terminal_hold`). While one runs the box is hidden (the window dropped, the app
//! and the fonts kept) and comes back when the terminal ends, on the same tab, read again.
//!
//! The state is here and the screen is behind `Screen`, so everything but the Wayland calls is
//! tested without a compositor. A second request of a tool waits in the app's slot until the first
//! has ended, as the terminal version's blocking call made it.
//!
//! Never:
//! - kill or signal a tool's terminal when the box closes: it is started free (no death signal
//!   with the surface) and released, the owner's decision (2026-11-28: the tool survives the box);
//! - run anything but the configured terminal's argv followed by the app's own tool argv: the
//!   guardrail test of `alpheus-center` lists the programs;
//! - log or show the argv: a failure to start is a fixed sentence;
//! - wait for the tool: its end is a descriptor of the loop (`Screen::watch`);
//! - keep the window while hidden, or draw for it.
//!
//! See: docs/features/control-center.md.

use crate::instance::{Answer, Owner, Request, answer};
use alpheus_center::app::App;
use alpheus_center::app::action::External;
use alpheus_center::app::run::open_preset;
use alpheus_center::backends::UnitAction;
use alpheus_common::config::terminals::Terminals;
use alpheus_common::exec::{Executor, Watched};
use std::os::fd::OwnedFd;
use std::sync::Arc;
use std::time::Instant;

/// What a tab asked to run outside the box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandOver {
    Tool(External),
    Unit((UnitAction, String)),
}

/// The command line of `h`: the terminal then the tool; a unit action goes through `terminal_hold`
/// so the terminal stays open to show what `systemctl` said (and to ask for authorisation).
pub fn argv(h: &HandOver, app: &App, t: &Terminals) -> Vec<String> {
    match h {
        HandOver::Tool(e) => t.terminal.iter().cloned().chain(app.external_argv(*e)).collect(),
        HandOver::Unit(job) => t.terminal_hold.iter().cloned().chain(App::system_unit_argv(job)).collect(),
    }
}

/// A surface that ends in any way leaves a running terminal alone: dropping the handle would kill it.
impl Drop for Handovers {
    fn drop(&mut self) {
        self.release();
    }
}

/// What the hand-over does to the screen: the window goes and comes back, and the loop listens to
/// the descriptor of the terminal's end.
pub trait Screen {
    /// Drops the window (the box, the scrims, the buffers).
    fn hide(&mut self);
    /// Creates the window again.
    fn show(&mut self);
    /// Wakes the loop when `fd` becomes readable (the child ended).
    fn watch(&mut self, fd: OwnedFd);
    /// Stops listening to the descriptor given to `watch`.
    fn unwatch(&mut self);
}

/// The terminal that runs, and what it runs.
struct Running {
    child: Box<dyn Watched>,
    what: HandOver,
}

/// The hand-overs of one surface (at most one terminal at a time, whether the box is hidden) and the
/// instance it holds: everything of the front that needs no compositor, so it is driven through
/// `turn` in tests.
pub struct Handovers {
    terminals: Terminals,
    exec: Arc<dyn Executor>,
    running: Option<Running>,
    hidden: bool,
    /// The lock and the socket of the one surface, until the close begins (`closing`).
    owner: Option<Owner>,
}

impl Handovers {
    pub fn new(terminals: Terminals, exec: Arc<dyn Executor>, owner: Option<Owner>) -> Self {
        Handovers { terminals, exec, running: None, hidden: false, owner }
    }

    /// The close begins: the instance goes first (the socket, then the lock), so a start from now on
    /// is a new surface and not a request to this dying one.
    pub fn closing(&mut self) {
        self.owner = None;
        self.release();
    }

    /// The terminal of a tool still running is let go, not signalled: it stays open on its own, as a
    /// terminal opened by hand (the owner's decision: the tool survives the box).
    fn release(&mut self) {
        if let Some(r) = self.running.take() {
            r.child.release();
        }
    }

    /// The box is not on screen (a tool runs and nobody asked for it back).
    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// One turn's work: the end of the running terminal, else the start of the one the app asks for.
    /// True when something happened (the turn ends there).
    pub fn tools(&mut self, app: &mut App, screen: &mut impl Screen, now: Instant) -> bool {
        if let Some(r) = self.running.as_mut() {
            if r.child.try_exit().is_none() {
                return false; // one at a time: the app's slot keeps the next request
            }
            let Running { what, .. } = self.running.take().expect("a running hand-over");
            screen.unwatch();
            self.reveal(app, screen);
            match what {
                HandOver::Tool(e) => app.external_done(e, Ok(()), now),
                HandOver::Unit(job) => app.system_unit_returned(&job, now),
            }
            return true;
        }
        let what = if let Some(e) = app.take_external() {
            HandOver::Tool(e)
        } else if let Some(job) = app.take_system_unit() {
            HandOver::Unit(job)
        } else {
            return false;
        };
        self.start(what, app, screen, now);
        true
    }

    /// Starts the terminal for `what`. A terminal that cannot start, or whose end cannot be watched, is a message and the box stays.
    fn start(&mut self, what: HandOver, app: &mut App, screen: &mut impl Screen, now: Instant) {
        let line = argv(&what, app, &self.terminals);
        let started = match line.split_first() {
            Some((program, rest)) => {
                let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
                // Free: no PDEATHSIG, so the terminal outlives the surface (`release` on close).
                self.exec.spawn_watched_free(program, &rest).ok()
            }
            None => None,
        };
        // A terminal whose end cannot be watched would leave the box hidden for good: a failed start.
        let watched = started.and_then(|child| child.exit_fd().map(|fd| (child, fd)));
        let Some((child, fd)) = watched else {
            let why = "cannot open the terminal".to_string();
            match what {
                HandOver::Tool(e) => app.external_done(e, Err(why), now),
                HandOver::Unit(job) => app.system_unit_done(&job, Err(why), now),
            }
            return;
        };
        screen.watch(fd);
        screen.hide();
        self.hidden = true;
        app.set_hidden(true);
        self.running = Some(Running { child, what });
    }

    /// The box back on screen, if it was hidden.
    fn reveal(&mut self, app: &mut App, screen: &mut impl Screen) {
        if std::mem::take(&mut self.hidden) {
            app.set_hidden(false);
            screen.show();
        }
    }

    /// What a second start asked for (`instance::answer`), done: a close, a tab (with its preset),
    /// the box back when it was hidden. The terminal of a tool, if one runs, is left alone.
    pub fn request(&mut self, r: Request, app: &mut App, screen: &mut impl Screen, now: Instant) {
        match answer(r, self.hidden) {
            Answer::Close => app.should_quit = true,
            Answer::Show => self.reveal(app, screen),
            Answer::Switch(tab, preset) => {
                app.go_tab(tab, now);
                if let Some(preset) = preset {
                    open_preset(app, preset);
                }
                self.reveal(app, screen);
            }
        }
    }
}

#[cfg(test)]
mod tests;
