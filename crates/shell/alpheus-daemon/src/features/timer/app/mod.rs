//! The focus timer's wiring: everything that ties the pure timer (`mod.rs`) to the running daemon.
//!
//! Never:
//! - start a thread: everything runs on the event loop;
//! - wait for the end's sound: it is started through the daemon's executor (the object every
//!   program the daemon runs goes through, which tests replace with a fake) and never waited for;
//! - wait for the power off command either: it is a watched child, its end heard on its pidfd by the
//!   event loop, and a failure to start or an error exit is told to the user;
//! - log the sound's or the power-off command, or a path: logs carry fixed words and numbers only
//!   (a command may name the user);
//! - power off before the warning: a late end warns first (`shutdown_step`).
//!
//! See: docs/features/timer.md, and
//! docs/decisions.md ("One deadline, armed only while a timer runs", "A change applies a due end
//! first").

mod controls;
mod scheduled;
mod state;

use crate::features::notify::Posting;
use crate::wayland::App;
use alpheus_bar::state::msg::Msg;
use alpheus_base::files::state_file;
use alpheus_base::log::write as log;
use alpheus_common::exec::watched::Watched;
use alpheus_common::paths;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_surface::deadline::DeadlineTimer;
use alpheus_timer::focus::change::Change;
use alpheus_timer::focus::chip::chip_with_shutdown;
use alpheus_timer::focus::end::{End, incoming};
use alpheus_timer::focus::label::{label_after, named};
use alpheus_timer::focus::lengths::Lengths;
use alpheus_timer::focus::timer::Timer as Model;
use alpheus_timer::popup::timer_popup::TimerPopup;
use alpheus_timer::poweroff::shutdown::Shutdown;
use alpheus_timer::steps::due::{change_step, step};
use alpheus_timer::steps::effects::{effects, spawn_sound};
use alpheus_timer::steps::lines::{change_line, end_line};
use alpheus_timer::steps::load_ctx::{LoadCtx, boot_time_secs};
use alpheus_timer::steps::loaded::load;
use alpheus_timer::steps::power_off::shutdown_refusal;
use alpheus_vocab::notify::incoming::Incoming;
use smithay_client_toolkit::reexports::calloop::RegistrationToken;
use std::time::Instant;

/// The timer's state on the app: the model, the `[timer]` lengths, its one deadline.
///
/// (`pub(crate)` means the item is visible inside the daemon, and nowhere outside it.)
pub(crate) struct TimerApp {
    /// `timer` is in `modules`: nothing else here runs without it.
    pub(crate) enabled: bool,
    pub(crate) model: Model,
    pub(crate) lengths: Lengths,
    /// Armed only while a timer runs.
    pub(crate) deadline: DeadlineTimer,
    /// The popup's countdown row, in minutes: kept for the session, never saved.
    pub(crate) minutes: u32,
    /// The running countdown's name, when the launcher gave one: never logged nor saved.
    label: Option<String>,
    /// The popup's own state, from the ask to the close (`rows`, `closed`): nothing while closed.
    popup: Option<TimerPopup>,
    /// When a `--timer popup` verb opened the popup. A second one within 250 ms is ignored: some
    /// compositors fire a key bind twice.
    pub(crate) verb_opened: Option<Instant>,
    /// The scheduled shutdown, beside the timer (never replacing it, never replaced by it).
    pub(crate) shutdown: Option<Shutdown>,
    /// When the warning was given (Unix ms), for the shutdown scheduled. Never saved: a restart
    /// warns again. A warning the machine slept through, or that the clock went back before, no
    /// longer counts (`shutdown::warning_holds`).
    pub(crate) warned: Option<u64>,
    /// The monotonic moment of that warning: with the wall-clock one it tells a sleep (the wall
    /// clock runs through it, this one does not) from a warning really watched to its end.
    pub(crate) warned_mono: Option<Instant>,
    /// When a due warning first waited for the notification server to own its name. It waits at
    /// most `SERVER_GRACE`: a warning nobody can see must not start the minute.
    pub(crate) deferred_since: Option<Instant>,
    /// A step is held because the session is locked (`lockscreen`): says so in the log once, and
    /// again once it is let go.
    pub(crate) lock_held: bool,
    /// When the last look found the session locked, while a step is held: a look answered that
    /// recently is not repeated (the deadline and the clock's tick, a moment apart, share one).
    pub(crate) lock_seen: Option<Instant>,
    /// The warning notice's id in the notification server, while it is shown.
    pub(crate) warn_id: Option<u32>,
    /// Armed only while a shutdown is scheduled.
    pub(crate) shutdown_deadline: DeadlineTimer,
    /// The power off command, from its start until its end is heard.
    pub(crate) poweroff: Option<PowerOffRun>,
}

/// The `[quick] poweroff` command while it runs: the watched child, and its pidfd's place on the
/// event loop, which is quiet until the command ends. Dropped, it lets the command run on (never
/// kills it): a power off that ends the session before it returns must not be cut short.
pub(crate) struct PowerOffRun {
    child: Option<Box<dyn Watched>>,
    watch: Option<RegistrationToken>,
}

impl Drop for PowerOffRun {
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            child.release();
        }
    }
}

impl TimerApp {
    /// Whether a click on `id` is on the shutdown warning. `own`: the id is still the shell's, read
    /// before the click (it removes a peer's entry); a warning whose notice left forgets its id.
    pub(crate) fn warning_clicked(&mut self, id: u32, own: bool) -> bool {
        let hit = self.warn_id == Some(id);
        if hit && !own {
            self.warn_id = None;
        }
        hit && own
    }

    /// The popup is open (answered `Opened`): only a verb's is debounced against a second verb, and
    /// the log says what the timer shows.
    pub(crate) fn opened(&mut self, by_verb: bool) {
        self.verb_opened = by_verb.then(Instant::now);
        log(&format!("timer shown ({})", self.model.word()));
    }

    /// The name once `change` has made the timer `after`: `name` when it starts a named countdown,
    /// else the one it had, for as long as its countdown lasts.
    fn carry_name(&mut self, change: Change, after: &Model, name: Option<String>) {
        self.label = name.or_else(|| label_after(self.label.take(), change, after));
    }

    /// The notice for an end, a countdown's starting with its name (which ends with it).
    fn notice(&mut self, end: End) -> Option<Incoming> {
        let n = incoming(end, &self.lengths)?;
        let label = matches!(end, End::Countdown { .. }).then(|| self.label.take()).flatten();
        Some(named(n, end, label.as_deref()))
    }

    pub(crate) fn new(config: &alpheus_config::bar::bar_config::BarConfig) -> TimerApp {
        TimerApp {
            enabled: config.modules.contains(&ModuleId::Timer),
            model: Model::Idle { done: false },
            lengths: Lengths::of(&config.timer),
            deadline: DeadlineTimer::new(),
            minutes: config.timer.countdown,
            label: None,
            popup: None,
            verb_opened: None,
            shutdown: None,
            warned: None,
            warned_mono: None,
            deferred_since: None,
            lock_held: false,
            lock_seen: None,
            warn_id: None,
            shutdown_deadline: DeadlineTimer::new(),
            poweroff: None,
        }
    }
}

/// The wall clock now, in Unix milliseconds. This is the one place the timer reads Unix time.
///
/// A clock set before 1970 reads as 0, and a time too large for the number reads as the largest
/// number: neither can happen in practice, and neither panics.
pub(crate) fn unix_ms() -> u64 {
    let Ok(since_epoch) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else { return 0 };
    u64::try_from(since_epoch.as_millis()).unwrap_or(u64::MAX)
}

/// The deadline fired. The event loop (calloop) has already dropped it, so `fired` is called
/// first to say so; then the wall clock decides what happened. The two parameters are what
/// the deadline's callback must take: the app, and the instant it fired.
fn timer_tick(app: &mut App, _: Instant) {
    app.timer.deadline.fired();
    app.timer_check_clock();
}

/// The shutdown's deadline fired: `fired` first (the loop has dropped it), then the clock decides.
fn shutdown_tick(app: &mut App, _: Instant) {
    app.timer.shutdown_deadline.fired();
    app.shutdown_check_clock();
}

impl App {
    /// Applies one change. This is the one path for every click, key and verb. Returns false when
    /// the change did nothing (or the module is off); the verbs then log `"nothing to <word>"`.
    /// `name` is the countdown's that `c` starts, from the launcher's timer row.
    pub(crate) fn timer_do(&mut self, c: Change, name: Option<String>) -> bool {
        if !self.timer.enabled {
            return false;
        }
        // An end that is already due comes first (see `change_step`). `before` is the timer after
        // that end, and `after` the timer after the change itself.
        let (before, end, after) = change_step(self.timer.model, c, &self.timer.lengths, unix_ms());
        if let Some(end) = end {
            self.timer.model = before;
            self.timer.save();
            log(end_line(end));
            self.timer_end(end);
        }
        if after == before {
            // The change did nothing, but an end happened: the chip and deadline still need
            // updating.
            if end.is_some() {
                self.timer_chip();
                self.timer.sync(self.loop_handle.as_ref(), self.popup.timer_shown());
            }
            return false;
        }
        self.timer.model = after;
        self.timer.carry_name(c, &after, name);
        // `Seen` only clears `done`, which is never saved, so there is nothing to write.
        if c != Change::Seen {
            self.timer.save();
        }
        if let Some(line) = change_line(&before, &after, c, &self.timer.lengths) {
            log(&line);
        }
        self.timer_chip();
        self.timer.sync(self.loop_handle.as_ref(), self.popup.timer_shown());
        true
    }

    /// Applies the end that passed, if one did, and keeps the chip and the deadline right. Called
    /// by the deadline and by the clock's minute tick (a suspended laptop's deadline is late). A
    /// deadline that fires early finds no end and only arms the next one. See docs/decisions.md,
    /// "The clock's minute tick re-checks the timer".
    pub(crate) fn timer_check_clock(&mut self) {
        if !self.timer.enabled {
            return;
        }
        // The shutdown has its own end, whatever the timer does (or does not run).
        self.shutdown_check_clock();
        if !self.timer.model.running() {
            return;
        }
        let (next, end, save) = step(self.timer.model, &self.timer.lengths, unix_ms());
        self.timer.model = next;
        if save {
            self.timer.save();
        }
        if let Some(end) = end {
            log(end_line(end));
            self.timer_end(end);
        }
        self.timer_chip();
        self.timer.sync(self.loop_handle.as_ref(), self.popup.timer_shown());
    }

    /// A countdown of `secs` named `label` (empty: unnamed), from the launcher's timer row: the
    /// `--timer start` change, with the name.
    pub(crate) fn timer_named(&mut self, secs: u32, label: String) {
        self.timer_do(Change::Seen, None);
        self.timer_do(Change::Countdown(u64::from(secs) * 1000), Some(label).filter(|l| !l.is_empty()));
    }

    /// Announces an end: the notice goes through alpheus's own notification server (only while
    /// that server owns its name, and never queued for later: a late notice is noise), and the
    /// sound plays if `effects` allows it.
    fn timer_end(&mut self, end: End) {
        let Some(n) = self.timer.notice(end) else { return };
        // `serving`: the notification server exists and owns its D-Bus name.
        let serving = self.notifications().is_some_and(|n| n.held());
        let fx = effects(serving, self.dnd.on(), self.bar.config.timer.sound.as_ref());
        if fx.notify {
            self.bus.post(n, Posting::PLAIN);
        } else if !serving && self.bar.config.modules.contains(&ModuleId::Notifications) {
            log("timer: no notification (not serving)");
        }
        if fx.sound
            && let Some(sound) = &self.bar.config.timer.sound
            && let Some(line) = spawn_sound(self.exec.as_ref(), sound)
        {
            log(&line);
        }
    }

    /// Sends the bar the chip as it reads now; the bar repaints only when the chip changed.
    fn timer_chip(&mut self) {
        let now = unix_ms();
        let chip = chip_with_shutdown(self.timer.model.chip(now, self.bar.config.timer.idle), self.timer.shutdown.as_ref(), now);
        if self.bar.apply(Msg::Timer(chip)) {
            self.dirty = true;
        }
        self.timer_refresh();
    }

    /// The popup's `closed` hook, run whatever closed the popup: `Seen` for an end it showed, then
    /// the deadline again, now without the popup's one-second tick. See docs/decisions.md, "The
    /// popup's one-second tick exists only while it is open".
    pub(crate) fn timer_closed(&mut self) {
        if let Some(c) = self.timer.closed() {
            self.timer_do(c, None);
        }
        self.timer.sync(self.loop_handle.as_ref(), self.popup.timer_shown());
    }

    /// Restores the state as it was left. Called at startup, once the event loop exists. A bad
    /// file is dropped; an end that passed while the daemon was down is applied once and silently
    /// (no notification, no sound); the chip is sent, the idle glyph too, and the deadline armed.
    pub(crate) fn timer_load(&mut self, now_ms: u64) {
        if !self.timer.enabled {
            return;
        }
        let text = state_file::read_timer(&paths::state_dir());
        let ctx =
            LoadCtx { boot_secs: boot_time_secs(), has_poweroff: shutdown_refusal(self.bar.config.quick.poweroff.as_ref()).is_none() };
        let loaded = load(text.as_deref(), &self.timer.lengths, now_ms, &ctx);
        self.timer.model = loaded.model;
        self.timer.shutdown = loaded.shutdown;
        self.timer.warned = None;
        if let Some(why) = loaded.dropped {
            self.timer.save();
            log(why.line());
        }
        if loaded.unreadable {
            log("timer: saved state unreadable, dropped");
            self.timer.save();
        } else if loaded.ended {
            self.timer.save();
            log("timer: ended while not running");
        }
        if !matches!(loaded.model, Model::Idle { .. }) {
            log(&format!("timer: restored {}", loaded.model.word()));
        }
        if loaded.shutdown.is_some() {
            log("timer: shutdown restored");
        }
        // A shutdown whose end passed while the daemon was off warns first, now.
        self.shutdown_check_clock();
        self.timer_chip();
        self.timer.sync(self.loop_handle.as_ref(), self.popup.timer_shown());
    }
}

#[cfg(test)]
mod tests;
