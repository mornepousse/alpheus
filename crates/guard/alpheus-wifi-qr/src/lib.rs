//! The Wi-Fi QR card: the connected network's QR code, shown on a card of `alpheus-card`.
//!
//! It reads the network's profile and password through `nmcli`, builds the `WIFI:` payload and
//! shows its QR code.
//!
//! Never:
//! - put the password in an argument, a log line or a `Debug`;
//! - keep it anywhere but in `alpheus_card::secret::Secret` (buffers that held it are wiped).
//!
//! See: docs/features/network.md.

pub mod card;
pub mod network;
