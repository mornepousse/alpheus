//! The calendar popup as a leaf: it holds the month on screen, answers a press, a key and the
//! wheel with a `CalendarOut`, and never names `App` or the host: the root maps the answer
//! (`App::calendar`, shell/popup/kinds.rs).
//!
//! Never:
//! - read the locale at start or keep anything while closed: the locale is read at each open (see
//!   docs/decisions.md, "The calendar's first day comes from the locale, read at each open");
//! - start a thread or a process.
//!
//! See: docs/features/calendar.md.

use crate::features::calendar::Calendar;
use crate::keys::Key;
use crate::list::Boxed;
use crate::log::write as log;
use crate::shell::popup::{Anchor as PopupAnchor, PopupClose, PopupPointer};

/// What the calendar asks of the root.
#[must_use]
pub(crate) enum CalendarOut {
    Nothing,
    /// Open the popup under `anchor` with these rows.
    Open {
        anchor: PopupAnchor,
        rows: Boxed,
    },
    /// Close it.
    Close(PopupClose),
    /// Paint these rows (another month).
    Repaint(Boxed),
}

/// The calendar's state: the month on screen, only from the ask to the close.
#[derive(Default)]
pub(crate) struct CalendarApp {
    shown: Option<Calendar>,
}

impl CalendarApp {
    /// Left press on the clock zone: the open of the calendar under it, or its close when it is
    /// `open` (a second click). `make` builds it: the locale's first day is read at each open, never at
    /// startup, and nothing is kept while closed.
    pub(crate) fn toggle(&mut self, open: bool, anchor: PopupAnchor, make: impl FnOnce() -> Calendar) -> CalendarOut {
        if open {
            return CalendarOut::Close(PopupClose::OutsideClick);
        }
        let calendar = make();
        let rows = crate::list::padded(&calendar.render());
        self.shown = Some(calendar);
        CalendarOut::Open { anchor, rows }
    }

    /// ← and → change the month, Escape closes. Any other key does nothing.
    pub(crate) fn key(&mut self, k: Key) -> CalendarOut {
        match k {
            Key::Left => self.scroll(-1),
            Key::Right => self.scroll(1),
            Key::Escape => CalendarOut::Close(PopupClose::Escape),
            _ => CalendarOut::Nothing,
        }
    }

    /// The wheel changes month.
    pub(crate) fn pointer(&mut self, kind: PopupPointer) -> CalendarOut {
        match kind {
            PopupPointer::Scroll(steps) => self.scroll(steps),
            _ => CalendarOut::Nothing,
        }
    }

    /// The month `months` later (earlier when negative), and the rows for it. The popup's height
    /// follows the month's number of weeks, and the repaint places the popup again when the size
    /// changed. No move (a scroll of 0, the end of the range, no calendar): nothing to repaint.
    fn scroll(&mut self, months: i32) -> CalendarOut {
        let Some(c) = self.shown.as_mut() else { return CalendarOut::Nothing };
        if !c.scroll(months) {
            return CalendarOut::Nothing;
        }
        log(&format!("calendar shows {}", c.month_text()));
        CalendarOut::Repaint(crate::list::padded(&c.render()))
    }

    /// The host opened the calendar (answered `Opened`).
    pub(crate) fn opened(&self) {
        if let Some(c) = &self.shown {
            log(&format!("calendar shown {}", c.month_text()));
        }
    }

    /// The popup went or was refused: the month is dropped.
    pub(crate) fn closed(&mut self) {
        self.shown = None;
    }
}

#[cfg(test)]
mod tests {
    //! The calendar alone: no host, no Wayland, one `check` helper over what a key or a press answers.
    use super::*;
    use crate::clock::LocalTime;

    fn anchor() -> PopupAnchor {
        PopupAnchor { output: "DP-1".into(), start: 0, end: 4 }
    }

    fn today() -> LocalTime {
        LocalTime { year: 2026, month: 10, day: 15, hour: 9, minute: 0, second: 0, weekday: 4 }
    }

    fn open() -> CalendarApp {
        let mut c = CalendarApp::default();
        assert!(matches!(c.toggle(false, anchor(), || Calendar::new(&today(), 1, false)), CalendarOut::Open { .. }));
        c
    }

    /// The month shown after `keys`, and what the last one answered.
    fn check(keys: &[Key]) -> (Option<String>, &'static str) {
        let mut c = open();
        let mut last = "nothing";
        for k in keys {
            last = match c.key(*k) {
                CalendarOut::Nothing => "nothing",
                CalendarOut::Open { .. } => "open",
                CalendarOut::Close(_) => "close",
                CalendarOut::Repaint(_) => "repaint",
            };
        }
        (c.shown.as_ref().map(Calendar::month_text), last)
    }

    #[test]
    fn the_arrows_move_the_month_and_repaint() {
        assert_eq!(check(&[Key::Right]), (Some("2026-11".into()), "repaint"));
        assert_eq!(check(&[Key::Left, Key::Left]), (Some("2026-08".into()), "repaint"));
    }

    #[test]
    fn escape_closes_and_other_keys_do_nothing() {
        assert_eq!(check(&[Key::Escape]).1, "close");
        assert_eq!(check(&[Key::Enter]), (Some("2026-10".into()), "nothing"));
    }

    #[test]
    fn a_second_press_closes_and_builds_nothing() {
        let mut c = CalendarApp::default();
        let out = c.toggle(true, anchor(), || unreachable!("the locale is read at an open only"));
        assert!(matches!(out, CalendarOut::Close(PopupClose::OutsideClick)));
    }

    #[test]
    fn the_wheel_scrolls_and_a_zero_scroll_repaints_nothing() {
        let mut c = open();
        assert!(matches!(c.pointer(PopupPointer::Scroll(2)), CalendarOut::Repaint(_)));
        assert!(matches!(c.pointer(PopupPointer::Scroll(0)), CalendarOut::Nothing));
        assert!(matches!(c.pointer(PopupPointer::Leave), CalendarOut::Nothing));
    }

    #[test]
    fn nothing_is_kept_once_closed() {
        let mut c = open();
        c.closed();
        assert!(c.shown.is_none());
        assert!(matches!(c.key(Key::Right), CalendarOut::Nothing), "a late key finds no month");
    }
}
