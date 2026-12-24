//! What Enter does on a Wi-Fi network, decided once for the control center (tools) and the bar's
//! panel (D-Bus): each maps its own network onto an [`EnterView`] and reads an [`EnterKind`].
//!
//! Never: read a network, run a command or name a transport: the view is plain data, and the
//! uuids and the command lines stay with the side that holds them.
//!
//! See: docs/features/control-center.md (Network), docs/decisions.md.

use super::WifiSecurity;
use crate::radios::quick_argv::refused;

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

/// What Enter does on a network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterKind {
    /// The one the radio is on: disconnect.
    Connected,
    /// A saved profile: bring it up, whatever its name.
    Saved,
    /// No key, a name nmcli can take: connect.
    Open,
    /// A new password network: ask for the password.
    Secured,
    /// Enterprise, WEP, other, or a name that cannot be an argument: `More…`.
    Unsupported,
}

/// Connected, then saved, then by whether nmcli can take the name, then by security.
pub fn enter_kind(v: &EnterView<'_>) -> EnterKind {
    if v.active {
        return EnterKind::Connected;
    }
    if v.saved {
        return EnterKind::Saved;
    }
    if v.lossy || refused(v.ssid) {
        return EnterKind::Unsupported;
    }
    match v.security {
        WifiSecurity::Open => EnterKind::Open,
        WifiSecurity::Psk => EnterKind::Secured,
        WifiSecurity::Other => EnterKind::Unsupported,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SSID: &[u8] = b"home-5g";

    fn view(security: WifiSecurity, saved: bool, active: bool) -> EnterView<'static> {
        EnterView::new(active, saved, SSID, security)
    }

    #[test]
    fn the_state_comes_before_the_name_and_the_security() {
        for security in [WifiSecurity::Open, WifiSecurity::Psk, WifiSecurity::Other] {
            // Connected wins over saved, saved or not.
            assert_eq!(enter_kind(&view(security, true, true)), EnterKind::Connected);
            assert_eq!(enter_kind(&view(security, false, true)), EnterKind::Connected);
            // Saved wins over the security.
            assert_eq!(enter_kind(&view(security, true, false)), EnterKind::Saved);
        }
        // A saved profile of a name nmcli would misread still comes up (by uuid).
        let dash = EnterView::new(false, true, b"-x", WifiSecurity::Psk);
        assert_eq!(enter_kind(&dash), EnterKind::Saved);
        let dash = EnterView::new(true, true, b"-x", WifiSecurity::Psk);
        assert_eq!(enter_kind(&dash), EnterKind::Connected);
    }

    #[test]
    fn a_new_network_goes_by_its_security() {
        assert_eq!(enter_kind(&view(WifiSecurity::Open, false, false)), EnterKind::Open);
        assert_eq!(enter_kind(&view(WifiSecurity::Psk, false, false)), EnterKind::Secured);
        assert_eq!(enter_kind(&view(WifiSecurity::Other, false, false)), EnterKind::Unsupported);
    }

    #[test]
    fn a_name_nmcli_would_misread_is_refused_before_the_security() {
        let latin1 = [0x43, 0x61, 0x66, 0xE9];
        for ssid in [&b"-x"[..], b"", b"a\0b", b"help", b"he", b"aa:bb:cc:dd:ee:ff", &latin1] {
            for security in [WifiSecurity::Open, WifiSecurity::Psk] {
                let v = EnterView::new(false, false, ssid, security);
                assert_eq!(enter_kind(&v), EnterKind::Unsupported, "{ssid:?}");
            }
        }
        let lossy = view(WifiSecurity::Open, false, false).lossy(true);
        assert_eq!(enter_kind(&lossy), EnterKind::Unsupported);
        let fine = EnterView::new(false, false, "Café".as_bytes(), WifiSecurity::Open);
        assert_eq!(enter_kind(&fine), EnterKind::Open);
    }
}
