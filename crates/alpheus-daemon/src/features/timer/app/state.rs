//! What the timer's state does on its own, handed the few things it reads: the event loop's handle
//! for a deadline or a watch, the popup for the Timer row. Nothing here calls `App`.
//!
//! Never: start a thread, wait for the power off command, or arm a deadline already armed for the
//! same instant.
//!
//! See: docs/features/timer.md

use super::{PowerOffRun, TimerApp, shutdown_tick, timer_tick, unix_ms};
use crate::features::timer::popup::{TimerAction, TimerPopup};
use crate::features::timer::steps::{SERVER_GRACE, same_deadline, shutdown_at, wait_for};
use crate::features::timer::{Timer as Model, saved_pair};
use crate::log::write as log;
use crate::shell::popup::{OpenPopup, PopupBody};
use crate::state_file;
use crate::wayland::App;
use alpheus_common::exec::Watched;
use alpheus_common::paths;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode};
use std::time::{Duration, Instant};

impl TimerApp {
    /// Writes the state file, or removes it when idle. A failure is logged by its kind only.
    pub(super) fn save(&self) {
        let text = saved_pair(&self.model, self.shutdown.as_ref());
        if let Err(e) = state_file::save_timer(&paths::state_dir(), text.as_deref()) {
            log(&format!("timer: state could not be saved ({:?})", e.kind()));
        }
    }

    /// The monotonic time since the warning was given; zero when none was (it then holds nothing).
    pub(super) fn warned_elapsed(&self) -> Duration {
        self.warned_mono.map_or(Duration::ZERO, |t| t.elapsed())
    }

    /// Runs `f` on the open popup and the timer, and returns its answer; Nothing when the timer
    /// popup is not open. (`f` is any function or closure taking those two and used exactly once.)
    pub(super) fn with_popup(&self, popup: &mut Option<OpenPopup>, f: impl FnOnce(&mut TimerPopup, &Model) -> TimerAction) -> TimerAction {
        match popup.as_mut().map(|p| &mut p.body) {
            Some(PopupBody::Timer(p)) => f(p, &self.model),
            _ => TimerAction::Nothing,
        }
    }

    /// Sets the one deadline: at the next change of the chip (or the end) while a timer runs, and
    /// none otherwise. A deadline already armed for that instant stays as it is. `shown`: the
    /// timer popup is open, so its one-second tick counts (it goes with the popup).
    pub(super) fn sync(&mut self, handle: Option<&LoopHandle<'static, App>>, shown: bool) {
        let now = unix_ms();
        // The next change is a Unix time; it becomes an `Instant` (the event loop's own clock) by
        // adding the wait to the current instant. `checked_add` gives None instead of overflowing.
        let at = match self.model.next_change(now, shown) {
            Some(t) => Instant::now().checked_add(wait_for(t, now)),
            None => None,
        };
        // Already armed for that instant: leave it, so the loop is not touched for nothing.
        if let (Some(armed), Some(at)) = (self.deadline.deadline(), at)
            && same_deadline(armed, at)
        {
            return;
        }
        self.deadline.sync_opt(handle, at, timer_tick);
    }

    /// Sets the shutdown's one deadline: the next step or chip minute while a shutdown is scheduled,
    /// none otherwise.
    pub(super) fn shutdown_sync(&mut self, handle: Option<&LoopHandle<'static, App>>) {
        // A warning waiting for the server wakes once more when the grace is spent.
        let grace = self.deferred_since.map(|t| t + SERVER_GRACE);
        let lock_seen = self.lock_seen.filter(|_| self.lock_held);
        let at = shutdown_at(self.shutdown, self.warned, self.warned_elapsed(), unix_ms(), Instant::now(), lock_seen, grace);
        if let (Some(armed), Some(at)) = (self.shutdown_deadline.deadline(), at)
            && same_deadline(armed, at)
        {
            return;
        }
        self.shutdown_deadline.sync_opt(handle, at, shutdown_tick);
    }

    /// Puts the power off command's pidfd on the event loop: readable once it has ended, quiet until
    /// then, so nothing wakes while it runs. A command nobody could hear is let go and logged.
    pub(super) fn shutdown_watch(&mut self, handle: Option<&LoopHandle<'static, App>>, child: Box<dyn Watched>) {
        // A command still running from an earlier power off goes first, its watch with it.
        self.shutdown_unwatch(handle);
        let watch = match (handle, child.exit_fd()) {
            (Some(handle), Some(fd)) => handle
                .insert_source(Generic::new(fd, Interest::READ, Mode::Level), |_, _, app: &mut App| Ok(app.shutdown_command_ready()))
                .ok(),
            _ => None,
        };
        if watch.is_none() {
            log("timer: shutdown power off not watched");
            child.release();
            return;
        }
        self.poweroff = Some(PowerOffRun { child: Some(child), watch });
    }

    /// Takes the power off command, running or not, off the loop; it runs on (`PowerOffRun`'s drop).
    pub(super) fn shutdown_unwatch(&mut self, handle: Option<&LoopHandle<'static, App>>) {
        let Some(mut run) = self.poweroff.take() else { return };
        if let (Some(handle), Some(token)) = (handle, run.watch.take()) {
            handle.remove(token);
        }
    }
}
