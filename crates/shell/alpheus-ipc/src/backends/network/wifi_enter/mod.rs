//! What Enter does on a Wi-Fi network, decided once for the control center and the bar's panel.
//!
//! The center (tools) and the panel (D-Bus) each map their own network onto an [`EnterView`]
//! and read an [`EnterKind`](kind::EnterKind).
//!
//! Never: read a network, run a command or name a transport: the view is plain data, and the
//! uuids and the command lines stay with the side that holds them.
//!
//! See: docs/features/control-center.md (Network), docs/decisions.md.

pub mod kind;

use crate::backends::network::wifi::security::WifiSecurity;

/// A network as the decision sees it.
#[derive(Debug, Clone, Copy)]
pub struct EnterView<'a> {
    active: bool,
    saved: bool,
    ssid: &'a [u8],
    security: WifiSecurity,
    lossy: bool,
}

impl<'a> EnterView<'a> {
    /// `active`: the radio is connected to it; `saved`: a profile exists for it; `ssid`: the name
    /// as bytes.
    pub fn new(active: bool, saved: bool, ssid: &'a [u8], security: WifiSecurity) -> Self {
        Self { active, saved, ssid, security, lossy: false }
    }

    /// The side's transport cannot hand the name over as it is (the executor's lossy conversion
    /// left U+FFFD in it): refused like a name nmcli would misread.
    pub fn lossy(self, lossy: bool) -> Self {
        Self { lossy, ..self }
    }
}
