//! The automatic behaviours of the desktop (`docs/features/auto.md`), each switched on by its own key
//! of `[auto]` and costing nothing while the key is absent: power saving, Shield on an untrusted Wi-Fi,
//! smart audio and the night light. One pure machine per behaviour, fed by the messages the daemon
//! already receives; the glue (`app.rs`) carries out what a machine orders.

mod app;
mod config;
mod power;

pub(crate) use app::AutoApp;
pub use config::{AutoConfig, NightLightConfig, Place, ShieldAuto};
pub use power::{PowerActs, PowerSaver};

/// What a machine asks the daemon to do. The machines only order: the glue runs.
// Constructed by the power saver, which comes in the next commits.
#[expect(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Order {
    /// Spawn `argv` through the executor; `what` is a fixed word, so it can be logged.
    Run { argv: Vec<String>, what: &'static str },
    /// A bubble, given only while the notification server holds the name.
    Notify { summary: String, body: String },
}
