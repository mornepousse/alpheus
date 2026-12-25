//! BlueZ on the system bus: the adapter and devices reader (`bluez`) and the Bluetooth source (`bt`).
//!
//! The Bluetooth source is built on the reader.

pub mod bluez;
pub mod bt;
pub mod bt_act;
pub mod bt_change;
pub mod bt_tap;
