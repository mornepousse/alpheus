//! Tests of what Enter does on a Wi-Fi network, as both sides decide it.

use crate::backends::network::wifi::security::WifiSecurity;
use crate::backends::network::wifi_enter::EnterView;
use crate::backends::network::wifi_enter::kind::{EnterKind, enter_kind};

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
