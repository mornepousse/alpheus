//! Network: NetworkManager via nmcli ("terse" mode -t).
//!
//! Never:
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools), docs/compositors.md (the workspace command's contract).

pub mod connection;
pub mod nm_cli;
pub mod status;
pub mod vpn_profile;
mod wifi;
mod wifi_enter;

use crate::backends::result::BResult;
use status::NetStatus;
use vpn_profile::VpnProfile;

pub use wifi::enter::Enter;
pub use wifi::enter_owned::WifiEnterOwned;
pub use wifi::security::WifiSecurity;
pub use wifi::{SAVED_MAX, WIFI_MAX, WifiNetwork};
pub use wifi_enter::EnterView;
pub use wifi_enter::kind::{EnterKind, enter_kind};

/// The profiles the VPN section lists, at most.
pub const VPN_MAX: usize = 16;

/// A NetworkManager uuid's longest, in bytes.
const UUID_MAX: usize = 64;

pub trait Network: Send + Sync {
    fn status(&self) -> BResult<NetStatus>;
    fn set_wifi(&self, on: bool) -> BResult<()>;
    /// The saved `vpn` and `wireguard` profiles, the active ones first, then by name, at most `VPN_MAX`.
    fn vpn_profiles(&self) -> BResult<Vec<VpnProfile>>;
    /// Brings a profile up or down (`nmcli connection up|down uuid <uuid>`, the panel's line).
    fn vpn_set(&self, uuid: &str, up: bool) -> BResult<()>;
    /// The Wi-Fi networks in range (`--rescan no`), at most `WIFI_MAX`, saved profiles matched by SSID.
    fn wifi_list(&self) -> BResult<Vec<WifiNetwork>>;
    /// Runs the panel's line for a connected, saved or open network.
    fn wifi_enter(&self, e: &WifiEnterOwned) -> BResult<()>;
    /// One rescan, when the radio is on; the rescan's own refusal (too soon after the last) is not an error.
    fn rescan(&self) -> BResult<()>;
    /// Whether NetworkManager says the connection is behind a captive portal (`CONNECTIVITY` = `portal`).
    fn portal(&self) -> BResult<bool>;
    /// Starts the QR program of `share_argv`, detached: it takes the terminal's window on its own.
    fn share(&self, argv: &[String]) -> BResult<()>;
}

/// NetworkManager's uuid as a program will pass it to nmcli, one argument: hexadecimal digits and
/// dashes only, never a leading dash, at most 64 bytes.
pub fn valid_uuid(s: &str) -> bool {
    (1..=UUID_MAX).contains(&s.len()) && !s.starts_with('-') && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}
