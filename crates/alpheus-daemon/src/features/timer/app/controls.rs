//! The timer's controls: the socket's verb, the popup's toggle and actions, the middle click.

use super::unix_ms;
use crate::shell::debounce::verb_debounced;
use crate::shell::host::ask::OpenAsk;
use crate::shell::popup::input::Input;
use crate::shell::popup::popup_body::PopupBody;
use crate::shell::popup::popup_close::PopupClose;
use crate::wayland::App;
use alpheus_bar::layout::target::Target;
use alpheus_base::log::write as log;
use alpheus_common::exec::argv::words;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::timer::{TIMER_MAX_SECS, TIMER_MIN_SECS, TimerVerb};
use alpheus_config::bar::module_id::ModuleId;
use alpheus_timer::focus::change::Change;
use alpheus_timer::focus::timer::Timer as Model;
use alpheus_timer::popup::timer_action::TimerAction;
use alpheus_timer::poweroff::shutdown_choice::ShutdownChoice;
use alpheus_timer::steps::power_off::shutdown_refusal;
use alpheus_vocab::popup::anchor::Anchor as PopupAnchor;
use std::time::Instant;

impl App {
    /// Handles an `alpheus-launch --timer …` request; it is answered before the launcher's own
    /// guard (see `shell/socket/glue/mod.rs`). The answer is an error when the module is not in
    /// `modules`, and Done otherwise. Every verb first applies `Seen`, so a `done` chip is
    /// dismissed; `"nothing to <word>"` goes to the log only when neither that nor the verb changed
    /// anything.
    pub(crate) fn timer_verb(&mut self, request: &Request) -> Reply {
        let Request::Timer(verb) = request else { return Reply::Done };
        if !self.timer.enabled {
            return Reply::Error("the timer module is not in modules".into());
        }
        // The popup verb toggles the popup. It does not go through `timer_do`; opening applies
        // `Seen`, which clears `done`.
        if *verb == TimerVerb::Popup {
            // A second verb right after the first opened the popup is the compositor firing the
            // key bind twice: ignore it.
            if self.popup.timer_shown() && verb_debounced(self.timer.verb_opened, Instant::now()) {
                log("timer: popup debounced");
                return Reply::Done;
            }
            self.timer_toggle(None);
            return Reply::Done;
        }
        // Nothing would run at the end: a shutdown is refused up front, never scheduled.
        if matches!(verb, TimerVerb::Shutdown(_))
            && let Some(refusal) = shutdown_refusal(words(self.bar.config.quick.poweroff.as_ref()))
        {
            return Reply::Error(refusal.into());
        }
        // The shutdown is a slot of its own: its verbs never touch the timer, and dismiss no `done`.
        match *verb {
            TimerVerb::Shutdown(secs) if (TIMER_MIN_SECS..=TIMER_MAX_SECS).contains(&secs) => {
                self.shutdown_do(ShutdownChoice::After(u64::from(secs) * 1000));
                return Reply::Done;
            }
            TimerVerb::Shutdown(_) => return Reply::Error("timer seconds out of range".into()),
            TimerVerb::ShutdownCancel => {
                if !self.shutdown_do(ShutdownChoice::Cancel) {
                    log("timer: nothing to shutdown-cancel");
                }
                return Reply::Done;
            }
            _ => {}
        }
        let change = match *verb {
            TimerVerb::Start(secs) if (TIMER_MIN_SECS..=TIMER_MAX_SECS).contains(&secs) => Change::Countdown(u64::from(secs) * 1000),
            // The request comes from a socket, so it is not trusted: the decoder checks the range
            // and so do we.
            TimerVerb::Start(_) => return Reply::Error("timer seconds out of range".into()),
            TimerVerb::Pomodoro => Change::Pomodoro,
            TimerVerb::Stopwatch => Change::Stopwatch,
            TimerVerb::Pause => Change::Pause,
            TimerVerb::Resume => Change::Resume,
            TimerVerb::Toggle => Change::Toggle,
            TimerVerb::Stop => Change::Stop,
            TimerVerb::Skip => Change::Skip,
            // Handled above; kept so that adding a verb forces a decision here.
            TimerVerb::Popup | TimerVerb::Shutdown(_) | TimerVerb::ShutdownCancel => return Reply::Done,
        };
        let seen = self.timer_do(Change::Seen);
        if !self.timer_do(change) && !seen {
            log(&format!("timer: nothing to {}", verb.word()));
        }
        Reply::Done
    }

    /// Carries out what the popup asked for.
    pub(crate) fn timer_action(&mut self, action: TimerAction) {
        match action {
            TimerAction::Nothing => {}
            TimerAction::Redraw => self.timer_refresh(),
            TimerAction::Close => self.popup_close(PopupClose::Escape),
            TimerAction::Do(c) => {
                self.timer_do(c);
                self.timer_refresh();
            }
            TimerAction::CancelShutdown => {
                self.shutdown_do(ShutdownChoice::Cancel);
                self.timer_refresh();
            }
        }
    }

    /// Draws the open popup again (`popup_paint` sends nothing to the screen when its rows did not
    /// change). Its actions first follow the timer, whoever changed it (a verb, the deadline, the
    /// clock): when the list of actions changes, the selection goes back to the first one.
    pub(crate) fn timer_refresh(&mut self) {
        if self.popup.timer_shown()
            && let Some(rows) = self.timer.rows(unix_ms())
        {
            self.popup_paint(rows);
        }
    }

    /// Opens the popup, or closes it if it is open. Called for a press on the chip, with its place
    /// (`anchor`), or for the verb, with None. A click grabs the keyboard; the verb takes the
    /// keyboard without a grab. The place is read before `Seen` is applied, because `Seen` can
    /// change the chip's width (`done` becomes the idle glyph).
    #[cold]
    pub(crate) fn timer_toggle(&mut self, anchor: Option<PopupAnchor>) {
        if self.popup.timer_shown() {
            self.popup_close(if anchor.is_some() { PopupClose::OutsideClick } else { PopupClose::Verb });
            return;
        }
        if !self.timer.enabled {
            return;
        }
        let (anchor, input) = match anchor {
            Some(a) => (a, Input::Grab),
            None => {
                if let Some(a) = self.timer_anchor() {
                    (a, Input::Keys)
                } else {
                    log("timer: no bar to open under");
                    return;
                }
            }
        };
        // `Seen` is applied once the popup is open, and the rows and the chip are made again after
        // it. The place was read before, as said above.
        let rows = self.timer.open_popup(unix_ms());
        self.popup.host_mut().ask_open(OpenAsk::popup(anchor, PopupBody::Timer, input, rows));
    }

    /// Where the verb opens the popup: under the chip on the focused output's bar, else (with
    /// `idle = "hidden"` there is no chip) under the bar's right end, as the quick panel does.
    /// See docs/decisions.md, "The verb opens the popup under the chip".
    fn timer_anchor(&self) -> Option<PopupAnchor> {
        let s = self.verb_bar()?;
        // `s.last` is the last grid drawn for that bar; its zones are the clickable areas, and the
        // chip's is the one aimed at the timer module.
        let zone = match &s.last {
            Some(grid) => grid.zones().iter().find(|z| z.target == Target::Module(ModuleId::Timer)),
            None => None,
        };
        match zone {
            Some(z) => Some(PopupAnchor { output: s.name.clone(), start: z.start, end: z.end }),
            None => self.quick_anchor(),
        }
    }

    /// A middle click on the chip: pauses or resumes a timer, dismisses `done`, and does nothing
    /// when idle. (A left click opens the popup; right click and wheel do nothing.)
    pub(crate) fn timer_middle_click(&mut self) {
        let c = match self.timer.model {
            Model::Idle { done: true } => Change::Seen,
            Model::Idle { done: false } => return,
            _ => Change::Toggle,
        };
        self.timer_do(c);
    }
}
