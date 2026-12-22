//! The automatic behaviours of the desktop (`docs/features/auto.md`), each switched on by its own key
//! of `[auto]` and costing nothing while the key is absent: power saving, Shield on an untrusted Wi-Fi,
//! smart audio and the night light. One pure machine per behaviour, fed by the messages the daemon
//! already receives; the glue (`app.rs`) carries out what a machine orders.

use crate::features::media::Control;

mod app;
mod gamma;
mod headset;
mod night;
mod power;
mod shield;

pub use alpheus_config::config::{AutoConfig, NightLightConfig, Place, ShieldAuto};
pub(crate) use app::{Ask, AutoApp, auto_changed, carry_out, night_request, night_row_now, night_tick, night_toggle_now};
pub use headset::{HeadsetPause, bt_address};
pub use night::{LocalMinute, NightLight, NightRow, Window, kelvin_at, window};
pub use power::{PowerActs, PowerSaver};
pub use shield::AutoShield;

/// What a machine asks the daemon to do. The machines only order: the glue runs.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Order {
    /// Spawn `argv` through the executor; `what` is a fixed word, so it can be logged.
    Run { argv: Vec<String>, what: &'static str },
    /// The power-saving bubble at this battery percent, given only while the notification server
    /// holds the name, and telling only what the `Run` orders before it got to start.
    Saving { percent: u8 },
    /// Switch Shield on (`true`) or off through its own command (`shield_switch`); its notice and
    /// its hook are Shield's, there is no bubble of ours.
    Shield(bool),
    /// `Pause` or `Play` to the one player of this unique name (smart audio). The name is never logged.
    Player { unique: String, control: Control },
}
