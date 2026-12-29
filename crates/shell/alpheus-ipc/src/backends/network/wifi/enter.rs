//! `Enter`, what Enter does on a network of the list.

use crate::backends::network::wifi::enter_owned::WifiEnterOwned;

/// What Enter does on a network, decided as the panel does: connected, then saved, then by the SSID
/// nmcli can take, then by security. `None`: nothing to run here (a connected network without a
/// profile, a refused SSID, or one that is not a plain password network).
pub enum Enter {
    Run(WifiEnterOwned),
    /// A new password network: `nmcli --ask device wifi connect <ssid>` in the window.
    Ask(String),
    /// Nothing the control center runs: the panel sends this one to `More…`.
    Unsupported,
    Nothing,
}
