//! The Automations page's changes, carried to what is running: the machines of `[auto]` made,
//! told or dropped, the night light's gamma bound or released, the clipboard bound or dropped, the
//! display profiles' switch, the Pomodoro's lengths, the dictation's limit. Each applies at its own
//! next use, as the key's row says; a change that starts or stops a source (or that a thread keeps
//! for its life) has restarted the daemon instead and is not here.

use crate::features::settings::Applied;
use crate::wayland::App;
use alpheus_common::settings::keys::Key;

pub(super) fn apply(app: &mut App, key: &'static Key) -> Applied {
    match key.path {
        "auto.night_light" | "auto.power_saver" | "auto.headset_pause" => {
            crate::features::auto::auto_changed(app);
            Applied::Now
        }
        // The trusted list is read by the network thread for its whole life: a change of it has
        // restarted the daemon (`class`), the start reads it.
        _ => Applied::AtNextStart,
    }
}
