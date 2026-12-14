//! The automatic behaviours of the desktop (`docs/features/auto.md`), each switched on by its own key
//! of `[auto]` and costing nothing while the key is absent: power saving, Shield on an untrusted Wi-Fi,
//! smart audio and the night light. One pure machine per behaviour, fed by the messages the daemon
//! already receives; the glue (`app.rs`) carries out what a machine orders.

mod config;

pub use config::{AutoConfig, NightLightConfig, Place, ShieldAuto};
