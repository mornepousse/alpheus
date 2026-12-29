//! The Displays tab's profile bar: moving along it and applying a profile.

use crate::app::center::App;
use alpheus_ipc::displays::profiles::plan::plan_profile;
use std::time::Instant;

impl App {
    /// Applies the profile called `name` as a trial: refused while a change is in progress, when
    /// the outputs are unknown, when no such profile exists or when the profile cannot be planned on
    /// the screens now connected; screens it names that are not connected are listed as ignored.
    pub(crate) fn apply_display_profile(&mut self, name: &str, now: Instant) {
        if self.displays_busy(now) {
            return;
        }
        let Some(outs) = self.data.displays.ready() else {
            self.toast("Displays: unknown state".into(), true, now);
            return;
        };
        let Some(p) = self.displays.profiles.iter().find(|p| p.name == name) else {
            self.toast(format!("Display profile \"{name}\" not found"), true, now);
            return;
        };
        match plan_profile(p, outs) {
            Err(e) => {
                let msg = format!("Profile \"{name}\" refused: {e}");
                self.status.error = Some(msg.clone());
                self.toast(msg, true, now);
            }
            Ok(pp) => {
                let notes = pp.absent.iter().map(|a| format!("{a} missing, ignored")).collect();
                self.start_trial(format!("Profile \"{name}\""), pp.plan, notes, now);
            }
        }
    }

    /// Moves the selection along the profile bar (the profiles, then "+ Save current"), stopping
    /// at both ends.
    pub(crate) fn profile_bar_move(&mut self, dir: i32) {
        let n = self.displays.profiles.len() as i32;
        self.displays.profile_sel = (self.displays.profile_sel as i32 + dir).clamp(0, n) as usize;
    }

    /// Enter on the profile bar: apply, or "+ Save current".
    pub(crate) fn profile_bar_activate(&mut self, now: Instant) {
        match self.displays.profiles.get(self.displays.profile_sel) {
            Some(profile) => {
                let name = profile.name.clone();
                self.apply_display_profile(&name, now);
            }
            None => self.open_save(now),
        }
    }
}
