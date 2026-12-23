//! The automatic behaviours of the desktop: one pure machine per behaviour (`model/`), and the glue
//! that carries out what a machine orders (`app/`) and holds the gamma controls (`gamma/`).

pub mod model;
pub(crate) use model::night;
pub(crate) use model::{AutoShield, HeadsetPause, NightLightConfig, NightRow, Order, PowerActs, PowerSaver};
#[cfg(test)]
pub(crate) use model::{Place, ShieldAuto};

mod app;
mod gamma;
pub(crate) use app::{Ask, AutoApp, auto_changed, carry_out, night_request, night_row_now, night_tick, night_toggle_now};
