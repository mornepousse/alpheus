//! The scheduled shutdown's wiring: the choice, the step due, its warning, the power off and its end.

use super::unix_ms;
use crate::features::notify::{NoticeOwner, Posting};
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_common::exec::argv::words;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_notify::notify::CloseReason;
use alpheus_timer::focus::text::length_text;
use alpheus_timer::poweroff::lockscreen;
use alpheus_timer::poweroff::shutdown;
use alpheus_timer::poweroff::shutdown_choice::ShutdownChoice;
use alpheus_timer::poweroff::shutdown_step::ShutdownStep;
use alpheus_timer::steps::dropped::Dropped;
use alpheus_timer::steps::hold::hold_after;
use alpheus_timer::steps::power_off::{deferral_after, poweroff_end, shutdown_refusal, shutdown_step, spawn_poweroff, warning_waits};
use smithay_client_toolkit::reexports::calloop::PostAction;
use std::time::{Duration, Instant};

/// How long a look that found the session locked answers the next ones: the two checks of a minute
/// (the deadline and the clock's tick) land within a moment of each other, and read `/proc` once.
const HELD_MEMO: Duration = Duration::from_secs(30);

impl App {
    /// Schedules or cancels the shutdown. A duration replaces the one pending (and its warning
    /// starts over); a cancel with none pending changes nothing and returns false. The timer is
    /// never touched.
    pub(crate) fn shutdown_do(&mut self, choice: ShutdownChoice) -> bool {
        if !self.timer.enabled {
            return false;
        }
        let now = unix_ms();
        let after = shutdown::apply(self.timer.shutdown, choice, now);
        if after == self.timer.shutdown {
            return false;
        }
        self.timer.shutdown = after;
        self.timer.warned = None;
        self.timer.deferred_since = None;
        self.timer.lock_held = false;
        self.shutdown_notice_close();
        self.timer.save();
        match choice {
            ShutdownChoice::Cancel => log("timer: shutdown cancelled"),
            ShutdownChoice::After(ms) => log(&format!("timer: shutdown scheduled ({})", length_text(ms))),
        }
        self.timer_chip();
        self.timer.shutdown_sync(self.loop_handle.as_ref());
        true
    }

    /// Takes the one step due, if any: the warning, or the power off. Called by the deadline, the
    /// clock's minute tick (a suspended laptop's deadline is late) and at load. The warning always
    /// comes first and a minute before the power off, even when the end is long past.
    pub(crate) fn shutdown_check_clock(&mut self) {
        let Some(s) = self.timer.shutdown else { return };
        // Nothing to run at the end: the shutdown goes before any warning.
        if shutdown_refusal(words(self.bar.config.quick.poweroff.as_ref())).is_some() {
            shutdown_drop_no_poweroff(self);
            return;
        }
        let memo = self.timer.lock_held && self.timer.lock_seen.is_some_and(|t| t.elapsed() < HELD_MEMO);
        let root = &self.bar.config.timer.proc_dir;
        let mut looked = None;
        let (after, warned, due) = shutdown_step(s, self.timer.warned, self.timer.warned_elapsed(), unix_ms(), || {
            let locked = memo || lockscreen::session_locked(root);
            looked = Some(locked);
            locked
        });
        // A step held by the lock says so once; the unlock that lets it go, once.
        let hold = hold_after(looked, memo, self.timer.lock_held, self.timer.lock_seen, Instant::now());
        self.timer.lock_held = hold.held;
        self.timer.lock_seen = hold.seen;
        if let Some(line) = hold.line {
            log(line);
        }
        let warn_due = matches!(due, Some(ShutdownStep::Warn { .. }));
        // Only a warning that is due waits for the server: anything else leaves no wait behind (a
        // clock that stepped back must not keep a past grace deadline armed).
        self.timer.deferred_since = deferral_after(self.timer.deferred_since, warn_due);
        if warn_due {
            // The notice must be seen before its minute starts: while the server has not yet taken
            // its name (the check runs at load, before it can), the warning waits for it, at most
            // `SERVER_GRACE`. The server's arrival re-runs this check.
            let module_on = self.bar.config.modules.contains(&ModuleId::Notifications);
            let serving = self.notifications().is_some_and(|n| n.held());
            let waited = self.timer.deferred_since.map_or(Duration::ZERO, |t| t.elapsed());
            if warning_waits(module_on, serving, waited) {
                self.timer.deferred_since.get_or_insert_with(Instant::now);
                self.timer_chip();
                self.timer.shutdown_sync(self.loop_handle.as_ref());
                return;
            }
        }
        self.timer.shutdown = after;
        self.timer.warned = warned;
        shutdown_run_step(self, due);
        self.timer_chip();
        self.timer.shutdown_sync(self.loop_handle.as_ref());
    }

    /// Sends the warning through alpheus's own notification server, and keeps its id to close it or
    /// to know its click. With no server serving the chip still shows the last minute, and one log
    /// line says the warning was not shown.
    fn shutdown_warn(&mut self) {
        let serving = self.notifications().is_some_and(|n| n.held());
        if !serving {
            log("timer: shutdown warning not shown (not serving)");
            return;
        }
        let id = self.bus.post(shutdown::warning(), Posting::exempt(Some(NoticeOwner::Timer)));
        self.timer.warn_id = (id != 0).then_some(id);
    }

    /// The command's pidfd turned readable: it has ended. Its end is read (which reaps it) and the
    /// watch goes with this answer. A failing exit is told to the user.
    pub(super) fn shutdown_command_ready(&mut self) -> PostAction {
        let Some(run) = self.timer.poweroff.as_mut() else { return PostAction::Remove };
        let Some(exit) = run.child.as_mut().and_then(|c| c.try_exit()) else { return PostAction::Continue };
        // The loop removes this watch on our answer: it must not be removed again.
        self.timer.poweroff = None;
        let (line, tell) = poweroff_end(exit);
        log(&line);
        if tell {
            self.shutdown_failed();
        }
        PostAction::Remove
    }

    /// Tells the user the power off did not happen: a critical notice, set apart from the user's
    /// rules like the warning (a drop or a mute must never hide it). With no server serving, one log
    /// line says it was not shown.
    fn shutdown_failed(&mut self) {
        if !self.notifications().is_some_and(|n| n.held()) {
            log("timer: shutdown failure not shown (not serving)");
            return;
        }
        self.bus.post(shutdown::failure(), Posting::exempt(None));
    }

    /// Closes the warning notice when it is shown (the shutdown was cancelled or went), unless a peer holds its id.
    fn shutdown_notice_close(&mut self) {
        let Some(id) = self.timer.warn_id.take().filter(|&id| self.notifications().is_some_and(|n| n.center().is_own(id))) else { return };
        let now = Instant::now();
        self.notify_act(|s| s.act(|c| c.close(id, CloseReason::Dismissed, now)));
    }

    /// The warning's Cancel: its notice was clicked, so only the shutdown is left to cancel.
    pub(crate) fn shutdown_notice_clicked(&mut self) {
        self.timer.warn_id = None;
        self.shutdown_do(ShutdownChoice::Cancel);
    }
}

/// Nothing is left to run at the end of the shutdown: it is dropped, with its warning.
fn shutdown_drop_no_poweroff(app: &mut App) {
    app.timer.shutdown = None;
    app.timer.warned = None;
    app.timer.deferred_since = None;
    app.timer.lock_held = false;
    app.shutdown_notice_close();
    app.timer.save();
    log(Dropped::NoPoweroff.line());
    app.timer_chip();
    app.timer.shutdown_sync(app.loop_handle.as_ref());
}

/// Runs the step that was due: the warning, or the power off.
fn shutdown_run_step(app: &mut App, due: Option<ShutdownStep>) {
    match due {
        Some(ShutdownStep::Warn { .. }) => {
            app.timer.deferred_since = None;
            app.timer.warned_mono = Some(Instant::now());
            app.timer.save();
            log("timer: shutdown warning");
            // A warning given again replaces the old notice.
            app.shutdown_notice_close();
            app.shutdown_warn();
        }
        Some(ShutdownStep::PowerOff) => {
            app.timer.save();
            app.shutdown_notice_close();
            match spawn_poweroff(app.exec.as_ref(), words(app.bar.config.quick.poweroff.as_ref())) {
                Ok(child) => {
                    log("timer: shutdown power off");
                    app.timer.shutdown_watch(app.loop_handle.as_ref(), child);
                }
                // The shutdown is gone and nothing powers off: the user is told.
                Err(line) => {
                    log(&line);
                    app.shutdown_failed();
                }
            }
        }
        None => {}
    }
}
