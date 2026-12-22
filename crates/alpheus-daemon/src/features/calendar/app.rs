//! The calendar popup's wiring: opens it under the clock, moves the month, closes it.
//!
//! Never:
//! - read the locale at start or keep anything while closed: the locale is read at each open (see
//!   docs/decisions.md, "The calendar's first day comes from the locale, read at each open");
//! - start a thread or a process.
//!
//! See: docs/features/calendar.md.

use crate::clock::LocalTime;
use crate::features::calendar::{Calendar, locale_first_day};
use crate::keys::Key;
use crate::log::write as log;
use crate::shell::host::{OpenAsk, PopupAsk, PopupKind};
use crate::shell::popup::{Anchor as PopupAnchor, Input, ModulePopup, PopupBody, PopupClose, PopupPointer};
use crate::wayland::App;
use smithay_client_toolkit::reexports::client::QueueHandle;

impl App {
    /// Left press on the clock zone: toggles the calendar under it (a second click closes it).
    pub(crate) fn calendar_toggle(&mut self, _qh: &QueueHandle<App>, anchor: PopupAnchor) {
        if matches!(self.popup.body(), Some(PopupBody::Calendar(_))) {
            self.popup.host_mut().close_popup(PopupKind::CALENDAR, PopupClose::OutsideClick);
            return;
        }
        // The locale's first day, read at each open: never at startup, and nothing kept while
        // closed.
        let calendar = Calendar::new(&LocalTime::now().0, locale_first_day(), self.bar.config.clock.week_numbers);
        let rows = crate::list::padded(&calendar.render());
        let (columns, height) = rows.cells();
        let ask =
            PopupAsk::new(PopupKind::Module(ModulePopup::Calendar), anchor, (columns, height), Input::Grab, PopupBody::Calendar(calendar));
        self.popup.host_mut().ask_open(OpenAsk::Popup(ask.painted(rows)));
    }

    /// The host opened the calendar (answered `Opened`): its first rows are painted.
    pub(crate) fn calendar_opened(&mut self) {
        if let Some(PopupBody::Calendar(c)) = self.popup.body() {
            log(&format!("calendar shown {month}", month = crate::shell::popup::calendar_month(c)));
        }
    }

    /// ← and → change the month, Escape closes. Any other key does nothing.
    pub(crate) fn calendar_key(&mut self, k: Key) {
        match k {
            Key::Left => self.calendar_scroll(-1),
            Key::Right => self.calendar_scroll(1),
            Key::Escape => self.popup.host_mut().close_popup(PopupKind::CALENDAR, PopupClose::Escape),
            _ => {}
        }
    }

    /// The wheel changes month.
    pub(crate) fn calendar_pointer(&mut self, _: Option<(u16, u16)>, kind: PopupPointer) {
        if let PopupPointer::Scroll(steps) = kind {
            self.calendar_scroll(steps);
        }
    }

    /// Shows the month `months` later (earlier when negative), and repaints. The popup's height
    /// follows the month's number of weeks, and the repaint places the popup again when the size
    /// changed.
    fn calendar_scroll(&mut self, months: i32) {
        // `let ... else` leaves the function when the open popup is not a calendar.
        let Some(PopupBody::Calendar(c)) = self.popup.body_mut() else { return };
        // No move (a scroll of 0, or the end of the range): nothing to repaint.
        if !c.scroll(months) {
            return;
        }
        let rows = crate::list::padded(&c.render());
        let month = crate::shell::popup::calendar_month(c);
        self.popup.host_mut().repaint(PopupKind::CALENDAR, rows);
        log(&format!("calendar shows {month}"));
    }
}
