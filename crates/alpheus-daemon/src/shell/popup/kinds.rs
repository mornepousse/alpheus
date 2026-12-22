//! What the generic popup code calls for one module popup: a `match` on the kind. The popup's own
//! asks and answers are the host's (`shell/host`, `applier.rs`); here only a press on its module and
//! its close are routed. The keys, the pointer and the flush are arms where they are called
//! (`popup_key`, `popup_pointer`, `popup_close`).
//!
//! A new popup: its variant, its body in `PopupBody` and `module_popup`, an arm in each `match` on
//! the kind (the compiler lists them), and the module's `popup` in `modules/mod.rs`.

use super::*;
use crate::features::calendar::{Calendar, CalendarOut, locale_first_day};
use crate::clock::LocalTime;
use crate::shell::host::{OpenAsk, PopupKind};
use crate::features::quick::Focus;

impl App {
    /// A press on its module (`click`, wayland/mod.rs): asks to open `p` under `anchor`, or closes
    /// it when it is open. `target` is the zone pressed (the quick panel's section).
    pub(crate) fn module_toggle(&mut self, p: ModulePopup, anchor: Anchor, target: &Target) {
        match p {
            ModulePopup::Calendar => {
                let (open, weeks) = (matches!(self.popup.body(), Some(PopupBody::Calendar)), self.bar.config.clock.week_numbers);
                let out = self.calendar.toggle(open, anchor, || Calendar::new(&LocalTime::now().0, locale_first_day(), weeks));
                self.popup.calendar(out);
            }
            ModulePopup::Quick => self.quick_toggle(Some(anchor), Focus::of(target)),
            ModulePopup::Media => self.media_toggle(anchor),
            ModulePopup::Panel => self.panel_toggle(anchor),
            ModulePopup::Power => self.power_toggle(anchor, Input::Grab),
            ModulePopup::Privacy => self.privacy_toggle(anchor),
            ModulePopup::Resources => self.resources_toggle(anchor),
            ModulePopup::Timer => self.timer_toggle(Some(anchor)),
        }
    }

    /// `popup_close`, once the body of `p` is dropped, whatever the reason: its timers and taps go.
    pub(super) fn module_closed(&mut self, p: ModulePopup) {
        match p {
            ModulePopup::Calendar => self.calendar.closed(),
            ModulePopup::Resources => self.resources.closed(),
            ModulePopup::Privacy => {}
            ModulePopup::Quick => self.quick_closed(),
            ModulePopup::Media | ModulePopup::Panel => self.media_closed(),
            ModulePopup::Power => self.power_closed(),
            ModulePopup::Timer => self.timer_closed(),
        }
    }
}

impl Popups {
    /// What the calendar answered: the host's ask, close or repaint (the root's one `match`).
    pub(crate) fn calendar(&mut self, out: CalendarOut) {
        match out {
            CalendarOut::Nothing => {}
            CalendarOut::Open { anchor, rows } => self.host_mut().ask_open(OpenAsk::popup(anchor, PopupBody::Calendar, Input::Grab, rows)),
            CalendarOut::Close(why) => self.host_mut().close_popup(PopupKind::CALENDAR, why),
            CalendarOut::Repaint(rows) => self.host_mut().repaint(PopupKind::CALENDAR, rows),
        }
    }
}
