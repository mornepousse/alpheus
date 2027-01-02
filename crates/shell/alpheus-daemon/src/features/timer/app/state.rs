//! What the timer's state does on its own, handed the few things it reads.
//!
//! They are the event loop's handle for a deadline or a watch, and the popup for the Timer row.
//! Nothing here calls `App`.
//!
//! Never: start a thread, wait for the power off command, or arm a deadline already armed for the
//! same instant.
//!
//! See: docs/features/timer.md

use super::{PowerOffRun, TimerApp, shutdown_tick, timer_tick, unix_ms};
use crate::wayland::App;
use alpheus_bar::input::button::Button;
use alpheus_bar::input::popup_pointer::PopupPointer;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_base::files::state_file;
use alpheus_base::log::write as log;
use alpheus_common::exec::watched::Watched;
use alpheus_common::paths;
use alpheus_surface::keys::key::Key;
use alpheus_timer::focus::change::Change;
use alpheus_timer::focus::saved::saved_pair;
use alpheus_timer::focus::timer::Timer as Model;
use alpheus_timer::popup::timer_action::TimerAction;
use alpheus_timer::popup::timer_popup::TimerPopup;
use alpheus_timer::steps::deadline::{same_deadline, shutdown_at, wait_for};
use alpheus_timer::steps::due::seen_at_close;
use alpheus_timer::steps::power_off::SERVER_GRACE;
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

    /// Runs `f` on the popup and the timer, and returns its answer; Nothing when no popup is held.
    /// (`f` is any function or closure taking those two and used exactly once.)
    fn with_popup(&mut self, f: impl FnOnce(&mut TimerPopup, &Model) -> TimerAction) -> TimerAction {
        let TimerApp { popup, model, .. } = self;
        popup.as_mut().map_or(TimerAction::Nothing, |p| f(p, model))
    }

    /// A key for the popup: ↑ ↓ Tab Shift+Tab, ← →, Enter, Space, Escape. `repeat` tells a held key
    /// from a fresh press.
    pub(crate) fn key(&mut self, k: Key, repeat: bool) -> TimerAction {
        self.with_popup(|p, t| p.key(t, k, repeat))
    }

    /// Hovering selects, a left press acts, the wheel over the Timer row changes its length.
    pub(crate) fn pointer(&mut self, cell: Option<(u16, u16)>, kind: PopupPointer) -> TimerAction {
        let Some(row) = cell.map(|(_, row)| row) else { return TimerAction::Nothing };
        match kind {
            PopupPointer::Motion => self.with_popup(|p, t| p.hover(t, row)),
            PopupPointer::Press(Button::Left) => self.with_popup(|p, t| p.press(t, row)),
            PopupPointer::Scroll(steps) => self.with_popup(|p, t| p.scroll(t, row, steps)),
            _ => TimerAction::Nothing,
        }
    }

    /// The popup made for an open, and its first rows. The Timer row starts at the session's last
    /// length.
    pub(crate) fn open_popup(&mut self, now_ms: u64) -> Boxed {
        self.popup = Some(TimerPopup::new(self.minutes, &self.model));
        self.rows(now_ms).unwrap_or_default()
    }

    /// The popup's rows as the timer reads now: its actions first follow the timer, whoever changed
    /// it (a verb, the deadline, the clock): when the list of actions changes, the selection goes
    /// back to the first one. None when no popup is held.
    pub(crate) fn rows(&mut self, now_ms: u64) -> Option<Boxed> {
        let TimerApp { popup, model, lengths, shutdown, label, .. } = self;
        let p = popup.as_mut()?;
        p.set_label(label.as_deref());
        p.set_shutdown(shutdown.is_some());
        p.follow(model);
        Some(p.render(model, lengths, now_ms))
    }

    /// The popup went (or was refused): the Timer row's length is kept for the next time it opens
    /// (for this session only, it is never saved), and the end it showed, if any, is to be seen
    /// (`seen_at_close`).
    pub(crate) fn closed(&mut self) -> Option<Change> {
        if let Some(p) = self.popup.take() {
            self.minutes = p.minutes;
        }
        seen_at_close(&self.model)
    }

    /// Sets the one deadline: at the next change of the chip (or the end) while a timer runs, and
    /// none otherwise. A deadline already armed for that instant stays as it is. `shown`: the
    /// timer popup is open, so its one-second tick counts (it goes with the popup).
    pub(crate) fn sync(&mut self, handle: Option<&LoopHandle<'static, App>>, shown: bool) {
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
