//! The calendar popup's wiring: asks to open it under the clock, moves the month, closes it. The
//! handlers take the popup and the host explicitly: nothing here is on `App`.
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
use crate::shell::host::{OpenAsk, PopupKind};
use crate::shell::popup::{Anchor as PopupAnchor, Input, PopupBody, PopupClose, PopupPointer, Popups};

/// Left press on the clock zone: asks for the calendar under it, or for its close when it is open
/// (a second click). `week_numbers`: `[clock] week_numbers`.
pub(crate) fn calendar_toggle(popup: &mut Popups, anchor: PopupAnchor, week_numbers: bool) {
    if matches!(popup.body(), Some(PopupBody::Calendar(_))) {
        popup.host_mut().close_popup(PopupKind::CALENDAR, PopupClose::OutsideClick);
        return;
    }
    // The locale's first day, read at each open: never at startup, and nothing kept while closed.
    let calendar = Calendar::new(&LocalTime::now().0, locale_first_day(), week_numbers);
    let rows = crate::list::padded(&calendar.render());
    popup.host_mut().ask_open(OpenAsk::popup(anchor, PopupBody::Calendar(calendar), Input::Grab, rows));
}

/// ← and → change the month, Escape closes. Any other key does nothing.
pub(crate) fn calendar_key(popup: &mut Popups, k: Key) {
    match k {
        Key::Left => calendar_scroll(popup, -1),
        Key::Right => calendar_scroll(popup, 1),
        Key::Escape => popup.host_mut().close_popup(PopupKind::CALENDAR, PopupClose::Escape),
        _ => {}
    }
}

/// The wheel changes month.
pub(crate) fn calendar_pointer(popup: &mut Popups, kind: PopupPointer) {
    if let PopupPointer::Scroll(steps) = kind {
        calendar_scroll(popup, steps);
    }
}

/// Shows the month `months` later (earlier when negative), and repaints. The popup's height
/// follows the month's number of weeks, and the repaint places the popup again when the size
/// changed.
fn calendar_scroll(popup: &mut Popups, months: i32) {
    // `let ... else` leaves the function when the open popup is not a calendar.
    let Some(PopupBody::Calendar(c)) = popup.body_mut() else { return };
    // No move (a scroll of 0, or the end of the range): nothing to repaint.
    if !c.scroll(months) {
        return;
    }
    let rows = crate::list::padded(&c.render());
    let month = crate::shell::popup::calendar_month(c);
    popup.host_mut().repaint(PopupKind::CALENDAR, rows);
    log(&format!("calendar shows {month}"));
}

/// The host opened the calendar (answered `Opened`): its first rows are painted.
pub(crate) fn calendar_opened(popup: &Popups) {
    if let Some(PopupBody::Calendar(c)) = popup.body() {
        log(&format!("calendar shown {month}", month = crate::shell::popup::calendar_month(c)));
    }
}
