//! What the generic popup code calls for one module popup: a `match` on the kind. The popup's own
//! asks and answers are the host's (`shell/host`, `applier.rs`); here only a press on its module and
//! its close are routed. The keys, the pointer and the flush are arms where they are called
//! (`popup_key`, `popup_pointer`, `popup_close`).
//!
//! A new popup: its variant, its body in `PopupBody` and `module_popup`, an arm in each `match` on
//! the kind (the compiler lists them), and the module's `popup` in `modules/mod.rs`.

use super::*;
use alpheus_base::sys::clock::LocalTime;
use alpheus_popups::calendar::{Calendar, locale_first_day};
use alpheus_quick::panel::focus_of;

impl App {
    /// A press on its module (`click`, wayland/app/mod.rs): asks to open `p` under `anchor`, or closes
    /// it when it is open. `target` is the zone pressed (the quick panel's section).
    pub(crate) fn module_toggle(&mut self, p: ModulePopup, anchor: Anchor, target: &Target) {
        match p {
            ModulePopup::Calendar => {
                let clock = &self.bar.config.clock;
                let (weeks, zones, calendars) = (clock.week_numbers, &clock.zones, &clock.calendars);
                let out = self.calendar.toggle(self.popup.calendar_shown(), anchor, || {
                    let now = LocalTime::now().0;
                    let secs = alpheus_common::local_time::unix_secs() as i64;
                    Calendar::open(&now, secs, locale_first_day(), weeks, zones, calendars)
                });
                self.popup.calendar_out(out);
            }
            ModulePopup::Quick => {
                let out = self.quick_toggle(Some(anchor), focus_of(target));
                self.map_quick(out);
            }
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
            ModulePopup::Quick => {
                let out = self.quick_closed();
                self.map_quick(out);
            }
            ModulePopup::Media | ModulePopup::Panel => self.media_closed(),
            ModulePopup::Power => self.power_closed(),
            ModulePopup::Timer => self.timer_closed(),
        }
    }
}
