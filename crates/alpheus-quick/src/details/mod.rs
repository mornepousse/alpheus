//! The lists behind a row: Wi-Fi, Bluetooth, VPN, Shield, do-not-disturb and the battery.

pub mod battery;
pub mod bt;
pub mod dnd;
pub mod shield;
pub mod vpn;
pub mod wifi;

// The front doors: what another feature's glue (the battery popup, the Tools menu) names.
pub use battery::battery_body;
pub use wifi::rows::qr_argv;

#[cfg(test)]
mod tests;
