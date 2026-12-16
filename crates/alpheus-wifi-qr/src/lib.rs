//! The Wi-Fi QR card: reads the connected network's profile and password through `nmcli`, builds the
//! `WIFI:` payload, and shows its QR code on a card of `alpheus-card`.
//!
//! Never:
//! - put the password in an argument, a log line or a `Debug`;
//! - keep it anywhere but in `alpheus_card::secret::Secret` (buffers that held it are wiped).
//!
//! See: docs/features/network.md.

pub mod app;
pub mod code;
pub mod nm;
pub mod payload;
