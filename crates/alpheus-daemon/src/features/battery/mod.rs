//! The battery: what UPower says of the laptop and its peripherals.

mod alert;
mod app;
mod panel;

pub use alpheus_config::config::{BatteryConfig, BatteryVisibility};
pub(crate) use app::{BatteryApp, Out, battery_request};
pub use crate::sources::dbus::charge::{ChargeAct, DbusChargeAct};
#[cfg(test)]
pub(crate) use crate::sources::dbus::upower::{DISPLAY_DEVICE, activate_if_absent};
pub(crate) use panel::{BatteryDetail, draw_row, shows as row_shows};

pub use alpheus_vocab::vocab::{BATTERY_FULL, Battery, Charge, ChargeLimit, Peripheral, PeripheralKind, PowerState};
