//! `WifiTap`, the tap of the quick panel's Wi-Fi.

use crate::session::taps::tap::Tap;

/// Names only: `WifiTap`, `BtTap` and `VpnTap` are one type, the compiler does not tell them apart.
pub type WifiTap = Tap;
