//! The power menu's state on the daemon: its question timer and when the verb opened it.
//!
//! Never: leave the timer armed once the menu is gone (`closed`), or arm it without a deadline of
//! the menu's own (the question's end, the countdown's next second).
//!
//! See: docs/features/power.md, docs/decisions.md ("The power menu has its own timer")

use crate::deadline::DeadlineTimer;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::Instant;

/// The power menu's timer and its verb's open time.
pub(crate) struct PowerApp {
    timer: DeadlineTimer,
    /// When `alpheus-launch --power` opened the menu (its re-fired press is ignored); None for a click.
    verb_opened: Option<Instant>,
}

impl PowerApp {
    pub(crate) fn new() -> PowerApp {
        PowerApp { timer: DeadlineTimer::new(), verb_opened: None }
    }

    /// Arms the timer at the menu's deadline, removes it without one.
    pub(crate) fn sync_deadline<D: 'static>(
        &mut self,
        handle: Option<&LoopHandle<'static, D>>,
        at: Option<Instant>,
        fire: fn(&mut D, Instant),
    ) {
        self.timer.sync_opt(handle, at, fire);
    }

    /// Called first by the timer's callback: calloop dropped the source.
    pub(crate) fn fired(&mut self) {
        self.timer.fired();
    }

    /// The menu opened: by the verb (`Some(now)`) or by a click, which has no verb press to repeat.
    pub(crate) fn opened(&mut self, by_verb: bool, now: Instant) {
        self.verb_opened = by_verb.then_some(now);
    }

    pub(crate) fn verb_opened(&self) -> Option<Instant> {
        self.verb_opened
    }

    /// The menu went, whatever closed it: the verb's debounce is forgotten and the timer goes.
    pub(crate) fn closed<D: 'static>(&mut self, handle: Option<&LoopHandle<'static, D>>, fire: fn(&mut D, Instant)) {
        self.verb_opened = None;
        self.timer.sync_opt(handle, None, fire);
    }
}

#[cfg(test)]
mod tests {
    //! Tests of the menu's timer and the verb's open time: nothing armed at rest, the timer only
    //! while the menu has a deadline, everything forgotten on close.
    use super::*;
    use smithay_client_toolkit::reexports::calloop::EventLoop;
    use std::time::Duration;

    fn noop(_: &mut (), _: Instant) {}

    #[test]
    fn nothing_is_armed_or_remembered_at_rest() {
        let p = PowerApp::new();
        assert!(!p.timer.is_armed());
        assert_eq!(p.verb_opened(), None);
    }

    #[test]
    fn the_timer_is_armed_only_while_the_menu_has_a_deadline_and_goes_on_close() {
        let l: EventLoop<'static, ()> = EventLoop::try_new().unwrap();
        let mut p = PowerApp::new();
        p.sync_deadline(Some(&l.handle()), None, noop);
        assert!(!p.timer.is_armed(), "no question pending: no timer");
        p.sync_deadline(Some(&l.handle()), Some(Instant::now() + Duration::from_secs(3)), noop);
        assert!(p.timer.is_armed());
        p.fired();
        assert!(!p.timer.is_armed(), "fired: gone until synced again");
        p.sync_deadline(Some(&l.handle()), Some(Instant::now() + Duration::from_secs(3)), noop);
        p.opened(true, Instant::now());
        p.closed(Some(&l.handle()), noop);
        assert!(!p.timer.is_armed(), "the menu went: the timer goes too");
        assert_eq!(p.verb_opened(), None, "and the debounce is forgotten");
    }

    #[test]
    fn only_a_verbs_open_is_remembered() {
        let (mut p, now) = (PowerApp::new(), Instant::now());
        p.opened(true, now);
        assert_eq!(p.verb_opened(), Some(now));
        p.opened(false, now);
        assert_eq!(p.verb_opened(), None, "a click's menu has no verb press to repeat");
    }
}
