//! The calendar popup as a leaf: the month on screen, and an `Out` for a press, a key, the wheel
//! or a clock tick.
//!
//! It never names `App` or the host: the root maps the answer (`App::calendar`, shell/popup/kinds.rs).
//!
//! Never:
//! - read the locale, zones or `.ics` files at start, or keep anything while closed: everything is
//!   read at each open and dropped at close (see docs/decisions.md, "The calendar's first day comes
//!   from the locale, read at each open");
//! - log a zone label, a calendar path or an event title;
//! - start a thread or a process.
//!
//! See: docs/features/calendar.md.

use crate::shell::popup::popup_close::PopupClose;
use alpheus_bar::input::button::Button;
use alpheus_bar::input::popup_pointer::PopupPointer;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_base::log::write as log;
use alpheus_base::sys::clock::LocalTime;
use alpheus_popups::calendar::popup::Calendar;
use alpheus_surface::keys::key::Key;
use alpheus_vocab::popup::anchor::Anchor as PopupAnchor;

/// What the calendar asks of the root.
#[must_use]
pub(crate) enum Out {
    Nothing,
    /// Open the popup under `anchor` with these rows.
    Open {
        anchor: PopupAnchor,
        rows: Boxed,
    },
    /// Close it.
    Close(PopupClose),
    /// Paint these rows (another month, day selection or world clock tick).
    Repaint(Boxed),
}

/// The calendar's state: the month on screen, only from the ask to the close.
#[derive(Default)]
pub(crate) struct CalendarApp {
    shown: Option<Calendar>,
}

impl CalendarApp {
    /// Left press on the clock zone: the open of the calendar under it, or its close when it is
    /// `open` (a second click). `make` builds it: the locale's first day, world clock zones and
    /// local `.ics` files are read at each open, never at startup, and nothing is kept while
    /// closed.
    pub(crate) fn toggle(&mut self, open: bool, anchor: PopupAnchor, make: impl FnOnce() -> Calendar) -> Out {
        if open {
            return Out::Close(PopupClose::OutsideClick);
        }
        let calendar = make();
        let rows = calendar.render_boxed();
        self.shown = Some(calendar);
        Out::Open { anchor, rows }
    }

    /// ← and → change the month; ↑/↓ (and Ctrl+P/Ctrl+N) step the selected day when local
    /// calendars are configured; Home or `t` returns to today; Escape closes. Any other key does
    /// nothing.
    pub(crate) fn key(&mut self, k: Key) -> Out {
        match k {
            Key::Left => self.scroll(-1),
            Key::Right => self.scroll(1),
            Key::Up | Key::CtrlP => self.step_day(-1),
            Key::Down | Key::CtrlN => self.step_day(1),
            Key::Home | Key::Char('t' | 'T') => self.jump_today(),
            Key::Escape => Out::Close(PopupClose::Escape),
            _ => Out::Nothing,
        }
    }

    /// The wheel changes month; a left press on a day cell selects that day when local calendars
    /// are configured.
    pub(crate) fn pointer(&mut self, cell: Option<(u16, u16)>, kind: PopupPointer) -> Out {
        match kind {
            PopupPointer::Scroll(steps) => self.scroll(steps),
            PopupPointer::Press(Button::Left) => self.select_at(cell),
            _ => Out::Nothing,
        }
    }

    /// Bar clock tick: refreshes today and any open world clocks without reading from disk,
    /// repainting only when something displayed changed. Does nothing while closed.
    pub(crate) fn tick(&mut self, now: &LocalTime, unix_secs: i64) -> Out {
        let Some(c) = self.shown.as_mut() else { return Out::Nothing };
        if !c.refresh_clock(now, unix_secs) {
            return Out::Nothing;
        }
        Out::Repaint(c.render_boxed())
    }

    /// The month `months` later (earlier when negative), and the rows for it. The popup's height
    /// follows the month's number of weeks, and the repaint places the popup again when the size
    /// changed. No move (a scroll of 0, the end of the range, no calendar): nothing to repaint.
    fn scroll(&mut self, months: i32) -> Out {
        let Some(c) = self.shown.as_mut() else { return Out::Nothing };
        if !c.scroll(months) {
            return Out::Nothing;
        }
        log(&format!("calendar shows {}", c.month_text()));
        Out::Repaint(c.render_boxed())
    }

    fn step_day(&mut self, delta: i32) -> Out {
        let Some(c) = self.shown.as_mut() else { return Out::Nothing };
        let before = c.shown;
        if !c.step_day(delta) {
            return Out::Nothing;
        }
        if c.shown != before {
            log(&format!("calendar shows {}", c.month_text()));
        }
        Out::Repaint(c.render_boxed())
    }

    fn jump_today(&mut self) -> Out {
        let Some(c) = self.shown.as_mut() else { return Out::Nothing };
        let before = c.shown;
        if !c.jump_today() {
            return Out::Nothing;
        }
        if c.shown != before {
            log(&format!("calendar shows {}", c.month_text()));
        }
        Out::Repaint(c.render_boxed())
    }

    fn select_at(&mut self, cell: Option<(u16, u16)>) -> Out {
        let Some((col, row)) = cell else { return Out::Nothing };
        // `render_boxed` wraps content in `padded`, which adds one blank pad cell on the left.
        let Some(content_col) = col.checked_sub(1) else { return Out::Nothing };
        let Some(c) = self.shown.as_mut() else { return Out::Nothing };
        if !c.select_at(content_col, row) {
            return Out::Nothing;
        }
        Out::Repaint(c.render_boxed())
    }

    /// The host opened the calendar (answered `Opened`).
    pub(crate) fn opened(&self) {
        if let Some(c) = &self.shown {
            log(&format!("calendar shown {}", c.month_text()));
        }
    }

    /// The popup went or was refused: the month, zones and events are dropped.
    pub(crate) fn closed(&mut self) {
        self.shown = None;
    }
}

#[cfg(test)]
mod tests {
    //! The calendar alone: no host, no Wayland, one `check` helper over what a key or a press answers.
    use super::*;
    use alpheus_popups::calendar::ics::Agenda;
    use alpheus_popups::calendar::zones::{LoadedZone, TzData};

    fn anchor() -> PopupAnchor {
        PopupAnchor { output: "DP-1".into(), start: 0, end: 4 }
    }

    fn today() -> LocalTime {
        LocalTime { year: 2026, month: 10, day: 15, hour: 9, minute: 0, second: 0, weekday: 4 }
    }

    fn open() -> CalendarApp {
        let mut c = CalendarApp::default();
        assert!(matches!(c.toggle(false, anchor(), || Calendar::new(&today(), 1, false)), Out::Open { .. }));
        c
    }

    /// The month shown after `keys`, and what the last one answered.
    fn check(keys: &[Key]) -> (Option<String>, &'static str) {
        let mut c = open();
        let mut last = "nothing";
        for k in keys {
            last = match c.key(*k) {
                Out::Nothing => "nothing",
                Out::Open { .. } => "open",
                Out::Close(_) => "close",
                Out::Repaint(_) => "repaint",
            };
        }
        (c.shown.as_ref().map(Calendar::month_text), last)
    }

    #[test]
    fn the_arrows_move_the_month_and_repaint() {
        assert_eq!(check(&[Key::Right]), (Some("2026-11".into()), "repaint"));
        assert_eq!(check(&[Key::Left, Key::Left]), (Some("2026-08".into()), "repaint"));
        assert_eq!(check(&[Key::Right, Key::Home]), (Some("2026-10".into()), "repaint"));
        assert_eq!(check(&[Key::Right, Key::Char('t')]), (Some("2026-10".into()), "repaint"));
    }

    #[test]
    fn escape_closes_and_other_keys_do_nothing() {
        assert_eq!(check(&[Key::Escape]).1, "close");
        assert_eq!(check(&[Key::Enter]), (Some("2026-10".into()), "nothing"));
        assert_eq!(check(&[Key::Up]), (Some("2026-10".into()), "nothing"), "without calendars, up/down do nothing");
    }

    #[test]
    fn a_second_press_closes_and_builds_nothing() {
        let mut c = CalendarApp::default();
        let out = c.toggle(true, anchor(), || unreachable!("the locale is read at an open only"));
        assert!(matches!(out, Out::Close(PopupClose::OutsideClick)));
    }

    #[test]
    fn the_wheel_scrolls_and_a_zero_scroll_repaints_nothing() {
        let mut c = open();
        assert!(matches!(c.pointer(None, PopupPointer::Scroll(2)), Out::Repaint(_)));
        assert!(matches!(c.pointer(None, PopupPointer::Scroll(0)), Out::Nothing));
        assert!(matches!(c.pointer(None, PopupPointer::Leave), Out::Nothing));
    }

    #[test]
    fn agenda_navigation_click_and_clock_tick_repaint_only_when_changed() {
        let mut c = CalendarApp::default();
        assert!(matches!(c.tick(&today(), 0), Out::Nothing), "closed: tick does nothing");
        let zones = vec![LoadedZone::new("UTC".into(), Some(TzData::utc()))];
        let opened = c.toggle(false, anchor(), || Calendar::with_loaded(&today(), 0, 1, false, zones, true, Agenda::default()));
        assert!(matches!(opened, Out::Open { .. }));

        // Up/Down step selected day when calendars are enabled.
        assert!(matches!(c.key(Key::Down), Out::Repaint(_)));
        assert_eq!(c.shown.as_ref().and_then(Calendar::selected), Some((2026, 10, 16)));
        assert!(matches!(c.key(Key::CtrlP), Out::Repaint(_)));
        assert_eq!(c.shown.as_ref().and_then(Calendar::selected), Some((2026, 10, 15)));

        // Left press on a day cell (padded left margin +1; grid_left=5 -> day 12 is Monday of row 4 at content col 5 -> popup col 6).
        assert!(matches!(c.pointer(Some((6, 4)), PopupPointer::Press(Button::Left)), Out::Repaint(_)));
        assert_eq!(c.shown.as_ref().and_then(Calendar::selected), Some((2026, 10, 12)));
        assert!(matches!(c.pointer(Some((6, 4)), PopupPointer::Press(Button::Left)), Out::Nothing), "same day: no repaint");

        // Clock tick: same minute does nothing; next minute repaints.
        assert!(matches!(c.tick(&today(), 30), Out::Nothing));
        assert!(matches!(c.tick(&LocalTime { minute: 1, ..today() }, 60), Out::Repaint(_)));
    }

    #[test]
    fn nothing_is_kept_once_closed() {
        let mut c = open();
        c.closed();
        assert!(c.shown.is_none());
        assert!(matches!(c.key(Key::Right), Out::Nothing), "a late key finds no month");
    }
}
