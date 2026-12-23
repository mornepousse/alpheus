//! The battery: what UPower says of the laptop and its peripherals.

mod alert;
mod app;
mod bus;
mod charge;
mod panel;

pub use alpheus_config::config::{BatteryConfig, BatteryVisibility};
pub(crate) use app::{BatteryApp, Out, battery_request};
#[cfg(test)]
pub(crate) use bus::DISPLAY_DEVICE;
pub use bus::Limitable;
pub(crate) use bus::{PATH as UPOWER_PATH, activate_if_absent, read_limitable};
pub use charge::{ChargeAct, DbusChargeAct};
pub(crate) use charge::{Charging, Keeper};
pub(crate) use panel::{BatteryDetail, draw_row, shows as row_shows};

pub use alpheus_vocab::vocab::{BATTERY_FULL, Battery, Charge, ChargeLimit, Peripheral, PeripheralKind, PowerState};
