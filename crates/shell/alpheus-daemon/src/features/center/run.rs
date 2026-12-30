//! The managed window's one terminal: started, focused, closed or switched on a press.
//!
//! It is forgotten when it ends; it takes everything it needs as arguments, so a test drives it
//! with the fake executor.
//!
//! Never: signal a process this did not start, or by a pattern; log anything but fixed words.
//! See: docs/features/control-center.md

use super::{GRACE, Seen, Step, managed_argv, press};
use alpheus_bar::launch::run::focus_window;
use alpheus_base::log::write as log;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::scope::{Spawner, has_program, wrap};
use alpheus_common::exec::watched::Watched;
use alpheus_compositor::state::compositor_state::CompositorState;
use alpheus_ipc::center_control::{self, show::Show};
use alpheus_ipc::config::terminals::window::{TermColors, window_argv};
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::verbs::center::CenterAsk;
use alpheus_notify::config_errors::{ConfigErrorsApp, Out};
use smithay_client_toolkit::reexports::calloop::RegistrationToken;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The terminal the daemon started: its handle, its place on the loop, its control token.
pub(crate) struct Managed {
    child: Option<Box<dyn Watched>>,
    watch: Option<RegistrationToken>,
    token: String,
    /// When it was started: read at a press, to tell a window still opening from one never shown.
    started: Instant,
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
    /// Where the terminal is looked up (`$PATH`).
    pub path_dirs: &'a [PathBuf],
    pub terminal: &'a Argv,
    pub focus: &'a Argv,
    pub colors: Option<TermColors>,
    /// The time of this press (the only clock read: no timer).
    pub now: Instant,
}

/// The daemon's side of the managed window: at rest one `None` and a counter.
pub(crate) struct Center {
    managed: Option<Managed>,
    counter: u32,
    /// Terminals no longer current that still run (their window was not found when a new one
    /// started): kept so their end is reaped, never released (a released child that ends is a
    /// zombie nobody reaps). Not capped: each is a terminal still running, so the list costs one
    /// pidfd per such terminal, and a cap could only be kept by releasing a live one.
    retired: Vec<Managed>,
    /// The loop watches of terminals dropped from the lists: the glue removes them.
    stale: Vec<RegistrationToken>,
    /// What this press learnt of the terminal, to be said: started, or the name of the one missing.
    terminal: Option<Result<(), String>>,
}

impl Center {
    pub(crate) fn new() -> Center {
        Center { managed: None, counter: 0, retired: Vec::new(), stale: Vec::new(), terminal: None }
    }

    /// The bubble the last press calls for: a terminal that is not found, once (`config_errors`).
    pub(crate) fn notice(&mut self, errors: &mut ConfigErrorsApp, serving: bool) -> Out {
        match self.terminal.take() {
            Some(result) => errors.terminal(result.as_ref().copied().map_err(String::as_str), serving),
            None => Out::Nothing,
        }
    }

    /// Does what a press of `ask` calls for, given the compositor's windows. Done in every case
    /// but a terminal that could not start and a window that could not be focused.
    pub(crate) fn press(&mut self, s: &Setup, ask: &CenterAsk, compositor: Option<&CompositorState>) -> Reply {
        self.reap(s.dir);
        let ours_pid = self.managed.as_ref().and_then(|m| m.child.as_ref()).and_then(|c| c.pid());
        let ours_alive = self.managed.as_mut().and_then(|m| m.child.as_mut()).is_some_and(|c| c.try_exit().is_none());
        let busy = ours_alive && self.managed.as_ref().is_some_and(|m| center_control::busy::is_busy(s.dir, &m.token));
        let young = self.managed.as_ref().is_some_and(|m| s.now.saturating_duration_since(m.started) < GRACE);
        match press(ask, &Seen { ours_alive, ours_pid, compositor, busy, young }) {
            Step::Start => return self.start(s, ask),
            Step::Focus { selector } => return focus(s, &selector),
            Step::FocusAndShow { selector } => {
                let focused = focus(s, &selector);
                if busy {
                    log("center: busy");
                }
                self.show(s, ask);
                return focused;
            }
            Step::Show => self.show(s, ask),
            Step::Wait => log("center: starting"),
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
    fn show(&self, s: &Setup, ask: &CenterAsk) {
        let (Some(m), Some(tab)) = (self.managed.as_ref(), ask.tab.as_ref()) else { return };
        if !center_control::send::send(s.dir, &m.token, &Show { tab: tab.clone(), then: ask.then.clone() }) {
            log("center: switch not delivered");
        }
    }

    /// Starts a new terminal; the old handle, if any, is let go (its window is not found, or it
    /// ended) with its control files.
    fn start(&mut self, s: &Setup, ask: &CenterAsk) -> Reply {
        self.forget(s.dir);
        // Looked up first: `systemd-run` starts and only then fails on a missing program.
        let program = s.terminal.program();
        if !has_program(s.path_dirs, program) {
            log("center: terminal not found");
            let name = Path::new(program).file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            self.terminal = Some(Err(name));
            return Reply::Error("the terminal could not start".into());
        }
        let token = format!("{}-{}", std::process::id(), self.counter);
        self.counter = self.counter.wrapping_add(1);
        // The window's own command holds the tab asked and this press's token: checked here.
        let Ok(command) = Argv::new(managed_argv(ask, &token)) else { return not_started() };
        let argv = wrap(s.spawner, window_argv(s.terminal, s.colors.as_ref(), &command));
        match argv.with(|program, args| s.exec.spawn_watched_free(program, args)) {
            Ok(child) => {
                log("center: opened");
                self.terminal = Some(Ok(()));
                self.managed = Some(Managed { child: Some(child), watch: None, token, started: s.now });
                Reply::Done
            }
            Err(_) => not_started(),
        }
    }

    /// Puts the terminal held away: one that ended goes with its files; one still running is kept
    /// in `retired` with its watch and its files (its window is not found, but it lives), so its
    /// end is reaped.
    fn forget(&mut self, dir: &Path) {
        let Some(mut old) = self.managed.take() else { return };
        if old.child.as_mut().is_some_and(|c| c.try_exit().is_none()) {
            self.retired.push(old);
        } else {
            self.stale.extend(old.watch.take());
            remove_files(dir, &old.token);
        }
    }

    /// Drops the retired terminals that have ended without their watch having been heard (none
    /// was set, or it is not yet served): a press is the moment, nothing polls.
    fn reap(&mut self, dir: &Path) {
        let (stale, retired) = (&mut self.stale, &mut self.retired);
        retired.retain_mut(|m| {
            let running = m.child.as_mut().is_some_and(|c| c.try_exit().is_none());
            if !running {
                stale.extend(m.watch.take());
                remove_files(dir, &m.token);
            }
            running
        });
    }

    /// The pidfd of a terminal not yet on the loop, with its token (the callback's name for it);
    /// None when there is none or it is watched.
    pub(crate) fn exit_fd_to_watch(&self) -> Option<(OwnedFd, String)> {
        let m = self.managed.as_ref().filter(|m| m.watch.is_none())?;
        Some((m.child.as_ref()?.exit_fd()?, m.token.clone()))
    }

    /// The terminal is on the loop under `token`.
    pub(crate) fn set_watch(&mut self, token: RegistrationToken) {
        if let Some(m) = self.managed.as_mut() {
            m.watch = Some(token);
        }
    }

    /// Nobody could hear the terminal's end: it is kept like a retired one (reaped at the next
    /// press), its window keeps running.
    pub(crate) fn unwatched(&mut self, dir: &Path) {
        if self.managed.as_ref().is_some_and(|m| m.watch.is_none()) {
            log("center: not watched");
            self.forget(dir);
        }
    }

    /// The watches of terminals dropped from the lists, for the glue to take off the loop.
    pub(crate) fn take_stale_watches(&mut self) -> Vec<RegistrationToken> {
        std::mem::take(&mut self.stale)
    }

    /// Whether the terminal named `token` has ended (its pidfd turned readable): it is reaped, its
    /// files go and it is forgotten. False while it still runs or when it is not ours (any more).
    pub(crate) fn ended(&mut self, dir: &Path, token: &str) -> bool {
        if let Some(i) = self.retired.iter().position(|m| m.token == token) {
            let gone = self.retired[i].child.as_mut().is_some_and(|c| c.try_exit().is_some());
            if gone {
                remove_files(dir, &self.retired.remove(i).token);
                log("center: ended");
            }
            return gone;
        }
        if self.managed.as_ref().is_none_or(|m| m.token != token) {
            return false;
        }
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
fn focus(s: &Setup, selector: &str) -> Reply {
    if focus_window(s.exec, s.focus, selector).is_err() {
        log("center: focus failed");
        return Reply::Error("the window could not be focused".into());
    }
    log("center: focused");
    Reply::Done
}

fn remove_files(dir: &Path, token: &str) {
    let _ = std::fs::remove_file(center_control::token::socket_path(dir, token));
    let _ = std::fs::remove_file(center_control::token::busy_path(dir, token));
}

#[cfg(test)]
impl Center {
    /// How many running terminals are kept to be reaped.
    pub(crate) fn retired_len(&self) -> usize {
        self.retired.len()
    }
}
