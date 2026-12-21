//! Do-not-disturb on the daemon's state: the one object that holds it (`DndApp`), the one path
//! that changes it (`dnd_apply`), its end's timer and the follow of a screen capture.
//!
//! Never:
//! - hold the state twice: `App` has this one object, and `on()` is read from its model;
//! - set the model anywhere but `DndApp::change` and `DndApp::load`, called by `dnd_apply` and
//!   `dnd_load` (a guardrail, `every_dnd_change_goes_through_dnd_apply`);
//! - arm the timer except while a timed do-not-disturb is on (`DndApp::sync_end`);
//! - start a thread or run a command (a guardrail, `the_tray_spawns_no_thread`, covers this file);
//! - panic (a guardrail, `the_notification_server_has_no_panicking_path`, covers this file).
//!
//! See: docs/features/notifications.md, and
//! docs/decisions.md ("The user's choice wins over a capture", "A timed do-not-disturb ends on the
//! wall clock").

use crate::config::{BarConfig, ModuleId};
use crate::deadline::DeadlineTimer;
use crate::features::dnd::Dnd;
use crate::log::write as log;
use crate::state_file;
use crate::wayland::App;
use alpheus_common::dnd_file::{parse_saved, saved_text};
use alpheus_common::launcher_ipc::{DND_MAX_SECS, DND_MIN_SECS, DndEnd};
use alpheus_common::paths;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::{Duration, Instant};

/// The slack past the longest `--for` that an `--until` may reach: a local `HH:MM` tomorrow is at
/// most 24 h away, and a clock change an hour either way.
const DND_UNTIL_SLACK_SECS: u64 = 3_600;

/// Do-not-disturb on the daemon: the model, the timer of its end, and whether a screen capture
/// was showing at the last look (`dnd_while_sharing` reacts to edges, so it needs the last value).
pub(crate) struct DndApp {
    model: Dnd,
    timer: DeadlineTimer,
    sharing_seen: bool,
}

impl DndApp {
    pub(crate) fn new() -> DndApp {
        DndApp { model: Dnd::default(), timer: DeadlineTimer::new(), sharing_seen: false }
    }

    /// Whether do-not-disturb is on: the model's word, never a copy of it.
    pub(crate) fn on(&self) -> bool {
        self.model.on
    }

    pub(crate) fn model(&self) -> Dnd {
        self.model
    }

    /// The model becomes `next`; the state before when it changed, None when it did not.
    fn change(&mut self, next: Dnd) -> Option<Dnd> {
        let before = std::mem::replace(&mut self.model, next);
        (before != next).then_some(before)
    }

    /// The state as it was left (startup).
    fn load(&mut self, loaded: Dnd) {
        self.model = loaded;
    }

    /// `Some(now)` when a capture started or ended since the last look; the look is kept.
    fn sharing_edge(&mut self, now: bool) -> Option<bool> {
        let edge = (self.sharing_seen != now).then_some(now);
        self.sharing_seen = now;
        edge
    }

    fn sharing_seen(&self) -> bool {
        self.sharing_seen
    }

    /// The end's timer: armed at the end while a timed do-not-disturb is on, removed otherwise.
    fn sync_end<D: 'static>(&mut self, handle: Option<&LoopHandle<'static, D>>, now: u64, tick: fn(&mut D, Instant)) {
        // The end is a Unix time; it becomes an `Instant` (the event loop's own clock) by adding
        // the wait to the current instant. `and_then` skips the step when there is no end, and
        // `checked_add` gives None instead of overflowing.
        let at = self.model.until.and_then(|u| Instant::now().checked_add(dnd_wait(u, now)));
        self.timer.sync_opt(handle, at, tick);
    }

    /// Called first by the timer's callback: calloop dropped the source.
    fn fired(&mut self) {
        self.timer.fired();
    }

    fn is_armed(&self) -> bool {
        self.timer.is_armed()
    }
}

/// The log line of a change: the cause when there is one, else the end of a timed one. The headless
/// tests wait on these words, so they are not changed lightly.
fn dnd_line(next: Dnd, why: &str, now: u64) -> String {
    let state = if next.on { "on" } else { "off" };
    match (why, next.until) {
        ("", Some(t)) if next.on => {
            format!("notifications: do not disturb {state} (ends in {} min)", t.saturating_sub(now).div_ceil(60))
        }
        ("", _) => format!("notifications: do not disturb {state}"),
        _ => format!("notifications: do not disturb {state} ({why})"),
    }
}

/// The Unix time a requested end falls at, `now` being the Unix time. The wire is not trusted:
/// a `For` outside 1 minute to 24 hours and an `Until` that is past, or more than 25 hours ahead,
/// are refused (an `Until` in the past turns nothing on). `saturating_add` stops at the largest
/// number instead of wrapping round, so no overflow.
pub(crate) fn dnd_end_unix(end: DndEnd, now: u64) -> Result<u64, String> {
    match end {
        DndEnd::For(s) if (DND_MIN_SECS..=DND_MAX_SECS).contains(&s) => Ok(now.saturating_add(u64::from(s))),
        DndEnd::For(_) => Err("do-not-disturb lasts 1 minute to 24 hours".into()),
        DndEnd::Until(t) if t > now && t - now <= u64::from(DND_MAX_SECS) + DND_UNTIL_SLACK_SECS => Ok(t),
        DndEnd::Until(_) => Err("the end must be within the next 24 hours".into()),
    }
}

/// How long to wait for an end at Unix time `until`: never more than the longest legal end (a file
/// holding a far one is re-checked then, `dnd_tick`), so `Instant + wait` cannot overflow.
fn dnd_wait(until: u64, now: u64) -> Duration {
    Duration::from_secs(until.saturating_sub(now).min(u64::from(DND_MAX_SECS) + DND_UNTIL_SLACK_SECS))
}

/// `[notifications] dnd_while_sharing` is on and both modules it needs are there. Read from the
/// configuration at each capture edge, so a change made in the control center applies at the next.
pub(crate) fn sharing_enabled(cfg: &BarConfig) -> bool {
    cfg.notifications.dnd_while_sharing && cfg.modules.contains(&ModuleId::Privacy) && cfg.modules.contains(&ModuleId::Notifications)
}

impl App {
    /// Every user path (the bell's middle click, the panel's row, the quick row): untimed, and the
    /// user's choice wins over a capture (docs/decisions.md, "The user's choice wins over a capture").
    pub(crate) fn set_dnd(&mut self, on: bool) {
        self.dnd_apply(Dnd::user(on), "");
    }

    /// The one path for every do-not-disturb change: the state kept, logged (`why` names a
    /// non-user cause), persisted ($XDG_STATE_HOME/alpheus/dnd), given to the server when on or off
    /// changes, shown by the muted bell without a server, and the end's timer moved. Nothing when it
    /// does not change.
    pub(crate) fn dnd_apply(&mut self, next: Dnd, why: &str) {
        let Some(before) = self.dnd.change(next) else {
            return;
        };
        // Saved before the line is logged, so whoever waits for the line finds the file written.
        if let Err(e) = state_file::save_dnd(&paths::state_dir(), next.saved().map(saved_text).as_deref()) {
            log(&format!("notifications: do not disturb could not be saved ({word})", word = crate::log::error_word(&e)));
        }
        // Logged whether a server runs or not (no session bus, mako holding the name): the bell's own
        // line needs a server.
        log(&dnd_line(next, why, unix_now()));
        if before.on != next.on {
            let on = next.on;
            self.notify_act(move |n| {
                n.act(|c| {
                    c.set_dnd(on);
                    Vec::new()
                });
            });
            self.hooks_dnd(on);
        }
        // No server: the muted bell shows the change itself.
        if self.notifications().is_none() && self.bar.notifications.is_some() {
            self.bell_without_server();
        }
        // The quick panel's row follows, whichever of the paths changed it.
        self.quick_refresh();
        self.dnd_timer_sync();
    }

    /// The option is on and both modules it needs are.
    fn dnd_sharing_enabled(&self) -> bool {
        sharing_enabled(&self.bar.config)
    }

    /// `[notifications] dnd_while_sharing`: on a capture's start or end (an edge, never a level),
    /// do-not-disturb follows through `Dnd::after_sharing`, which keeps the user's choice (docs/decisions.md,
    /// "The user's choice wins over a capture").
    /// Nothing without the option, the `privacy` module or the `notifications` module (the state is
    /// loaded and served only with it).
    pub(crate) fn dnd_sharing_follow(&mut self) {
        if !self.dnd_sharing_enabled() {
            return;
        }
        let Some(now) = self.dnd.sharing_edge(self.bar.privacy.shown().screen.active()) else {
            return;
        };
        let why = if now { "screen shared" } else { "screen sharing ended" };
        self.dnd_apply(self.dnd.model().after_sharing(now), why);
    }

    /// The state as it was left (startup, with the loop handle made): an end already passed, or a
    /// capture's turning on, reads as off, and the file is rewritten (or removed) to say so.
    pub(crate) fn dnd_load(&mut self, now: u64) {
        let dir = paths::state_dir();
        let read = state_file::read_dnd(&dir).map(|t| parse_saved(&t));
        let loaded = Dnd::loaded(read, now);
        if loaded.saved() != read
            && let Err(e) = state_file::save_dnd(&dir, loaded.saved().map(saved_text).as_deref())
        {
            log(&format!("notifications: do not disturb could not be saved ({word})", word = crate::log::error_word(&e)));
        }
        self.dnd.load(loaded);
        self.dnd_timer_sync();
    }

    /// The end's timer, moved to the model's end.
    fn dnd_timer_sync(&mut self) {
        self.dnd.sync_end(self.loop_handle.as_ref(), unix_now(), App::dnd_tick);
    }

    /// The timer fired: calloop dropped it (`fired` first), then the wall clock decides.
    fn dnd_tick(app: &mut App, _: Instant) {
        app.dnd.fired();
        app.dnd_check_clock();
    }

    /// Whether the wall clock has reached the end: do-not-disturb goes off (or, during a share with
    /// the option on, hands over to sharing); if not yet (the monotonic timer is early, or a far end
    /// was clamped) the timer is armed for the rest. Called by the timer and by every clock tick. See
    /// docs/decisions.md, "A timed do-not-disturb ends on the wall clock".
    pub(crate) fn dnd_check_clock(&mut self) {
        let model = self.dnd.model();
        if model.until.is_none() {
            return;
        }
        let sharing = self.dnd_sharing_enabled() && self.dnd.sharing_seen();
        let next = model.expired(unix_now(), sharing);
        if next != model {
            self.dnd_apply(next, if sharing { "screen shared" } else { "timer ended" });
        } else if !self.dnd.is_armed() {
            self.dnd_timer_sync();
        }
    }
}

/// The wall clock in Unix seconds; 0 if the clock reads before 1970.
fn unix_now() -> u64 {
    alpheus_common::local_time::unix_secs()
}

#[cfg(test)]
mod tests;
