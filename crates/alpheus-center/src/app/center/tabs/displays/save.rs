//! Saving the screens as they are now as a profile: the name entry, the replace question, the file.

use super::save_dialog::SaveDialog;
use crate::app::center::App;
use crate::state::overlay::Overlay;
use alpheus_ipc::displays::profiles::{self, from_outputs};
use std::time::Instant;

impl App {
    /// Opens the name entry of "+ Save current" (refused while the outputs are unknown).
    pub(crate) fn open_save(&mut self, now: Instant) {
        if self.data.displays.ready().is_none() {
            self.toast("Displays: unknown state".into(), true, now);
            return;
        }
        self.overlay = Overlay::SaveProfile(SaveDialog::default());
    }

    /// Enter in the name entry: asks for confirmation if the profile
    /// exists, otherwise saves.
    pub(crate) fn save_enter(&mut self, now: Instant) {
        let Overlay::SaveProfile(d) = &self.overlay else { return };
        let name = d.name.trim().to_string();
        if d.replace {
            let yes = d.yes_focused;
            return self.save_answer(yes, now);
        }
        if name.is_empty() {
            return;
        }
        if self.displays.profiles.iter().any(|p| p.name == name) {
            self.overlay = Overlay::SaveProfile(SaveDialog { name, replace: true, yes_focused: false });
        } else {
            self.save_current(&name, now);
        }
    }

    /// Answer to "Replace the profile?": yes saves, no closes.
    pub(crate) fn save_answer(&mut self, yes: bool, now: Instant) {
        let Overlay::SaveProfile(d) = &self.overlay else { return };
        let name = d.name.trim().to_string();
        if yes {
            self.save_current(&name, now);
        } else {
            self.overlay = Overlay::None;
        }
    }

    /// Saves the screens as they are now as the profile `name` (replacing one of that name) in
    /// `displays.toml`, unless that file was unreadable at startup.
    fn save_current(&mut self, name: &str, now: Instant) {
        self.overlay = Overlay::None;
        if self.displays.profiles_invalid {
            // The file loaded was invalid: never overwrite what we couldn't read.
            let msg = "invalid displays.toml: fix it before saving".to_string();
            self.status.error = Some(msg.clone());
            self.toast(msg, true, now);
            return;
        }
        let Some(outs) = self.data.displays.ready() else {
            self.toast("Displays: unknown state".into(), true, now);
            return;
        };
        let p = from_outputs(name, outs);
        let mut list = self.displays.profiles.clone();
        match list.iter().position(|x| x.name == name) {
            Some(k) => list[k] = p,
            None => list.push(p),
        }
        let r = match &self.displays.profiles_path {
            Some(path) => profiles::save(path, &list),
            None => Err("no configuration directory".into()),
        };
        match r {
            Ok(()) => {
                self.displays.profiles = list;
                let msg = format!("Profile \"{name}\" saved");
                self.status.last = Some(msg.clone());
                self.toast(msg, false, now);
            }
            Err(e) => {
                let msg = format!("Profile \"{name}\" not saved: {e}");
                self.status.error = Some(msg.clone());
                self.toast(msg, true, now);
            }
        }
    }
}
