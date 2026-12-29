//! `Listed`, a VPN profile as the detail lists it.
//!
//! Never: write a file, run a command, read a clock (the caller passes `now`), log a profile, or panic.
//! See: docs/features/quick-settings.md

use alpheus_sources::network::vpn::vpn_kind::VpnKind;

/// A profile as the detail lists it: `state` is its active connection's, None when it has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub uuid: String,
    pub label: String,
    pub kind: VpnKind,
    pub state: Option<u32>,
}
