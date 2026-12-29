//! The battery: what UPower says of the laptop and its peripherals.

mod app;

pub(crate) use app::{BatteryApp, Out, battery_request};

#[cfg(test)]
mod tests;
