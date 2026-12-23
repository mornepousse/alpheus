//! The battery: what UPower says of the laptop and its peripherals.

mod app;

pub use alpheus_config::config::{BatteryConfig, BatteryVisibility};
pub use alpheus_sources_dbus::dbus::charge::{ChargeAct, DbusChargeAct};
pub(crate) use app::{BatteryApp, Out, battery_request};

pub use alpheus_vocab::vocab::{BATTERY_FULL, Battery, Charge, ChargeLimit, Peripheral, PeripheralKind, PowerState};
