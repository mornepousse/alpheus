//! The Automations page's changes, carried to what is running: the machines of `[auto]` made,
//! told or dropped, the night light's gamma bound or released, the clipboard bound or dropped, the
//! display profiles' switch, the Pomodoro's lengths, the dictation's limit. Each applies at its own
//! next use, as the key's row says; a change that starts or stops a source (or that a thread keeps
//! for its life: the trusted Wi-Fi list, the charge limit) has restarted the daemon instead, and the
//! start reads it.

use crate::features::settings::Applied;
use crate::features::timer::Lengths;
use crate::wayland::App;
use alpheus_common::settings::keys::Key;

pub(super) fn apply(app: &mut App, key: &'static Key) -> Applied {
    match key.path {
        "auto.night_light" | "auto.power_saver" | "auto.headset_pause" => crate::features::auto::auto_changed(app),
        "clipboard.enabled" => crate::features::clipboard::app::clipboard_changed(app),
        "displays.auto" => {
            let auto = app.bar.config.displays.auto;
            app.displays.iter_mut().for_each(|d| d.set_auto(auto));
        }
        "timer.work" | "timer.short_break" | "timer.long_break" | "timer.rounds" => {
            app.timer.lengths = Lengths::of(&app.bar.config.timer);
        }
        "voice.max_seconds" => app.voice.set_max_seconds(app.bar.config.voice.max_seconds),
        // The trusted list and the charge limit: the restart.
        _ => return Applied::AtNextStart,
    }
    Applied::Now
}
