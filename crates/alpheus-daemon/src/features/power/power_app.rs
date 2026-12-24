//! The power menu as a leaf: the menu itself, its question timer and when the verb opened it. It
//! answers a key, a press or a tick with a `PowerAction`; the root maps it (`App::power_action`).
//!
//! Never: leave the timer armed once the menu is gone (`closed`), or arm it without a deadline of
//! the menu's own (the question's end, the countdown's next second).
//!
//! See: docs/features/power.md, docs/decisions.md ("The power menu has its own timer")

use crate::features::power::app::pointer;
use alpheus_bar::input::popup_pointer::PopupPointer;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_base::log::write as log;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_popups::power::{countdown::countdown_log, menu::Power, power_action::PowerAction};
use alpheus_surface::deadline::DeadlineTimer;
use alpheus_surface::keys::key::Key;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use std::time::Instant;

/// The power menu's timer and its verb's open time.
pub(crate) struct PowerApp {
    /// The open menu (made at the ask, dropped at the close): nothing while closed.
    menu: Option<Power>,
    timer: DeadlineTimer,
    /// When `alpheus-launch --power` opened the menu (its re-fired press is ignored); None for a click.
    verb_opened: Option<Instant>,
}

impl PowerApp {
    pub(crate) fn new() -> PowerApp {
        PowerApp { menu: None, timer: DeadlineTimer::new(), verb_opened: None }
    }

    /// The menu made for an open, and its first rows; None when no row is configured.
    pub(crate) fn open(&mut self, config: &BarConfig) -> Option<Boxed> {
        let menu = Power::new(config)?;
        let rows = menu.render();
        self.menu = Some(menu);
        Some(rows)
    }

    /// `f` on the open menu, logging a countdown that starts or is cancelled (`countdown_log`);
    /// Nothing when none is open.
    fn with(&mut self, f: impl FnOnce(&mut Power) -> PowerAction) -> PowerAction {
        let Some(p) = self.menu.as_mut() else { return PowerAction::Nothing };
        let before = p.counting.map(|c| c.entry);
        let action = f(p);
        if let Some(line) = countdown_log(before, p.counting.map(|c| c.entry), action) {
            log(&line);
        }
        action
    }

    /// ↑ ↓ Tab Shift+Tab, Enter, Space, Escape; `repeat` tells the model a key is held, which it
    /// follows only to move.
    pub(crate) fn key(&mut self, k: Key, repeat: bool, now: Instant) -> PowerAction {
        self.with(|p| p.key(k, repeat, now))
    }

    /// One entry per row: hovering selects, a left press activates.
    pub(crate) fn pointer(&mut self, cell: Option<(u16, u16)>, kind: PopupPointer, now: Instant) -> PowerAction {
        self.with(|p| pointer(p, cell, kind, now))
    }

    /// The question's 3 s are up, or the countdown's next second (or end) came.
    pub(crate) fn due(&mut self, now: Instant) -> PowerAction {
        self.with(|p| p.due(now))
    }

    /// The open menu's rows; None when none is open.
    pub(crate) fn rows(&self) -> Option<Boxed> {
        self.menu.as_ref().map(Power::render)
    }

    /// The menu's next deadline (the question's end, the countdown's next second).
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.menu.as_ref().and_then(Power::deadline)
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
        if let Some(menu) = &self.menu {
            log(&format!("power menu shown ({})", menu.describe()));
        }
    }

    pub(crate) fn verb_opened(&self) -> Option<Instant> {
        self.verb_opened
    }

    /// The menu went, whatever closed it: the verb's debounce is forgotten and the timer goes.
    pub(crate) fn closed<D: 'static>(&mut self, handle: Option<&LoopHandle<'static, D>>, fire: fn(&mut D, Instant)) {
        self.verb_opened = None;
        self.menu = None;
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
    fn closing_the_menu_removes_the_timer_and_forgets_the_verb() {
        let l: EventLoop<'static, ()> = EventLoop::try_new().unwrap();
        let mut p = PowerApp::new();
        p.sync_deadline(Some(&l.handle()), Some(Instant::now() + Duration::from_secs(3)), noop);
        p.opened(true, Instant::now());
        assert!(p.timer.is_armed());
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

    /// The menu alone, no host: what a key answers once it is open, and that a closed one answers nothing.
    #[test]
    fn the_menu_answers_keys_while_open_and_nothing_after() {
        let (mut p, now) = (PowerApp::new(), Instant::now());
        assert_eq!(p.key(Key::Escape, false, now), PowerAction::Nothing, "no menu: nothing");
        assert!(p.rows().is_none() && p.deadline().is_none());
        assert!(p.open(&BarConfig::default()).is_some());
        assert_eq!(p.key(Key::Escape, false, now), PowerAction::Close);
        let l: EventLoop<'static, ()> = EventLoop::try_new().unwrap();
        p.closed(Some(&l.handle()), noop);
        assert!(p.rows().is_none() && p.key(Key::Escape, false, now) == PowerAction::Nothing, "dropped with the popup");
    }

    #[test]
    fn a_menu_with_no_row_does_not_open() {
        let quick = alpheus_config::panels::quick_config::QuickConfig {
            lock: vec![],
            logout: vec![],
            reboot: vec![],
            poweroff: vec![],
            ..Default::default()
        };
        let mut p = PowerApp::new();
        assert!(p.open(&BarConfig { quick, ..BarConfig::default() }).is_none());
        assert!(p.rows().is_none());
    }
}
