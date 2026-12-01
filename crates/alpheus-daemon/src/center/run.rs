//! The managed window's one terminal: started, focused, closed or switched on a press, and
//! forgotten when it ends. The glue to the event loop is `app.rs`; this half takes everything it
//! needs as arguments, so a test drives it with the fake executor.
//!
//! The terminal is a free watched child (no PDEATHSIG, in a systemd scope when the user manager
//! exists): it outlives the bar, and dropping this lets it run on. Its end is heard on its pidfd
//! by the loop, so nothing here waits or polls.
//!
//! Never:
//! - signal a process this did not start, or by a pattern: closing is SIGTERM to our child's own
//!   group (`Watched::terminate`);
//! - log anything but the fixed words below (a command, a tool, a tab, a path, a token).
//!
//! See: docs/features/control-center.md.

use super::{Seen, Step, managed_argv, press};
use crate::compositor::CompositorState;
use crate::launcher::run::{Spawner, focus_argv, wrap};
use crate::log::write as log;
use alpheus_common::center_control::{self, Show};
use alpheus_common::config::terminals::{TermColors, window_argv};
use alpheus_common::exec::{Executor, Watched};
use alpheus_common::launcher_ipc::{CenterAsk, Reply};
use smithay_client_toolkit::reexports::calloop::RegistrationToken;
use std::os::fd::OwnedFd;
use std::path::Path;

/// The terminal the daemon started: its handle, its place on the loop, its control token.
pub(crate) struct Managed {
    child: Option<Box<dyn Watched>>,
    watch: Option<RegistrationToken>,
    token: String,
}

impl Drop for Managed {
    /// The window outlives the bar: a handle dropped is never a kill.
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            child.release();
        }
    }
}

/// What a press needs from the daemon: the executor, where the control files live, the
/// launcher's terminal and focus commands, the theme's colours.
pub(crate) struct Setup<'a> {
    pub exec: &'a dyn Executor,
    pub dir: &'a Path,
    pub spawner: Spawner,
    pub terminal: &'a [String],
    pub focus: &'a [String],
    pub colors: Option<TermColors>,
}

/// The daemon's side of the managed window: at rest one `None` and a counter.
pub(crate) struct Center {
    managed: Option<Managed>,
    counter: u32,
    /// The loop watch of a terminal forgotten while it ran: the glue removes it.
    stale: Option<RegistrationToken>,
}

impl Center {
    pub(crate) fn new() -> Center {
        Center { managed: None, counter: 0, stale: None }
    }

    /// Does what a press of `ask` calls for, given the compositor's windows. Done in every case
    /// but a terminal that could not start.
    pub(crate) fn press(&mut self, s: &Setup, ask: &CenterAsk, compositor: Option<&CompositorState>) -> Reply {
        let ours_alive = self.managed.as_mut().and_then(|m| m.child.as_mut()).is_some_and(|c| c.try_exit().is_none());
        let busy = ours_alive && self.managed.as_ref().is_some_and(|m| center_control::is_busy(s.dir, &m.token));
        match press(ask, &Seen { ours_alive, compositor, busy }) {
            Step::Start => return self.start(s, ask),
            Step::Focus { selector } => {
                focus(s, &selector);
                log("center: focused");
            }
            Step::FocusAndShow { selector } => {
                focus(s, &selector);
                log("center: focused");
                if busy {
                    log("center: busy");
                }
                self.show(s, ask);
            }
            Step::Close => {
                if let Some(c) = self.managed.as_mut().and_then(|m| m.child.as_mut()) {
                    c.terminate();
                }
                log("center: closed");
            }
            Step::Nothing => log("center: busy"),
        }
        Reply::Done
    }

    /// Writes the tab (and tool) asked to the window's control socket, which never waits.
    fn show(&mut self, s: &Setup, ask: &CenterAsk) {
        let (Some(m), Some(tab)) = (self.managed.as_ref(), ask.tab.as_ref()) else { return };
        if !center_control::send(s.dir, &m.token, &Show { tab: tab.clone(), then: ask.then.clone() }) {
            log("center: switch not delivered");
        }
    }

    /// Starts a new terminal; the old handle, if any, is let go (its window is not found, or it
    /// ended) with its control files.
    fn start(&mut self, s: &Setup, ask: &CenterAsk) -> Reply {
        self.forget(s.dir);
        let token = format!("{}-{}", std::process::id(), self.counter);
        self.counter = self.counter.wrapping_add(1);
        let argv = wrap(s.spawner, window_argv(s.terminal, s.colors.as_ref(), &managed_argv(ask, &token)));
        let Some((prog, args)) = argv.split_first() else { return not_started() };
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match s.exec.spawn_watched_free(prog, &args) {
            Ok(child) => {
                log("center: opened");
                self.managed = Some(Managed { child: Some(child), watch: None, token });
                Reply::Done
            }
            Err(_) => not_started(),
        }
    }

    /// Lets go of the terminal held, whatever its state: its watch is left for the glue to remove,
    /// its files go, a running window keeps running.
    fn forget(&mut self, dir: &Path) {
        let Some(mut old) = self.managed.take() else { return };
        self.stale = old.watch.take();
        remove_files(dir, &old.token);
    }

    /// The pidfd of a terminal not yet on the loop; None when there is none or it is watched.
    pub(crate) fn exit_fd_to_watch(&self) -> Option<OwnedFd> {
        let m = self.managed.as_ref().filter(|m| m.watch.is_none())?;
        m.child.as_ref()?.exit_fd()
    }

    /// The terminal is on the loop under `token`.
    pub(crate) fn set_watch(&mut self, token: RegistrationToken) {
        if let Some(m) = self.managed.as_mut() {
            m.watch = Some(token);
        }
    }

    /// Nobody could hear the terminal's end: it is let go, its window keeps running.
    pub(crate) fn unwatched(&mut self, dir: &Path) {
        if self.managed.as_ref().is_some_and(|m| m.watch.is_none()) {
            log("center: not watched");
            self.forget(dir);
        }
    }

    /// The watch of a terminal let go, once, for the glue to take off the loop.
    pub(crate) fn take_stale_watch(&mut self) -> Option<RegistrationToken> {
        self.stale.take()
    }

    /// Whether the terminal has ended (its pidfd turned readable): its files go and it is
    /// forgotten. False while it still runs or when there is none.
    pub(crate) fn ended(&mut self, dir: &Path) -> bool {
        let gone = self.managed.as_mut().and_then(|m| m.child.as_mut()).is_some_and(|c| c.try_exit().is_some());
        if gone && let Some(m) = self.managed.take() {
            remove_files(dir, &m.token);
            log("center: ended");
        }
        gone
    }
}

fn not_started() -> Reply {
    log("center: terminal not started");
    Reply::Error("the terminal could not start".into())
}

/// Brings the window `selector` names to the front through the launcher's `focus` command.
fn focus(s: &Setup, selector: &str) {
    let argv = focus_argv(s.focus, selector);
    if let Some((prog, args)) = argv.split_first() {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let _ = s.exec.spawn(prog, &args);
    }
}

fn remove_files(dir: &Path, token: &str) {
    let _ = std::fs::remove_file(center_control::socket_path(dir, token));
    let _ = std::fs::remove_file(center_control::busy_path(dir, token));
}
