//! Tests of the quick panel's command lines.

use crate::radios::quick_argv::*;

fn line(v: Vec<String>) -> String {
    v.join(" ")
}

#[test]
fn argv_of_each_kind() {
    assert_eq!(line(airplane_argv(true)), "rfkill block wlan bluetooth wwan");
    assert_eq!(line(airplane_argv(false)), "rfkill unblock wlan bluetooth wwan");
    assert_eq!(line(kbd_argv("tpacpi::kbd_backlight", 2)), "brightnessctl --class=leds --device=tpacpi::kbd_backlight set 2");
    assert_eq!(line(wifi_enter_argv(WifiEnter::Disconnect { uuid: "u-1" })), "nmcli connection down uuid u-1");
    assert_eq!(line(wifi_enter_argv(WifiEnter::Saved { uuid: "u-1" })), "nmcli connection up uuid u-1");
    assert_eq!(line(wifi_enter_argv(WifiEnter::Open { ssid: "cafe-guest" })), "nmcli device wifi connect cafe-guest");
    assert_eq!(line(wifi_enter_argv(WifiEnter::Secured { ssid: "home-5g" })), "nmcli --ask device wifi connect home-5g");
    assert_eq!(line(vpn_argv("u-2", true)), "nmcli connection up uuid u-2");
    assert_eq!(line(vpn_argv("u-2", false)), "nmcli connection down uuid u-2");
}

#[test]
fn a_network_that_looks_like_an_option_is_one_element() {
    let v = wifi_enter_argv(WifiEnter::Open { ssid: "-x a b" });
    assert_eq!(v.last().map(String::as_str), Some("-x a b"));
    assert_eq!(v.len(), 5);
}

#[test]
fn a_control_character_is_refused() {
    for ssid in ["a\nb", "a\rb", "a\x1bb", "a\x7fb", "a\0b"] {
        assert!(refused(ssid.as_bytes()), "{ssid:?}");
    }
    assert!(!refused("café wifi".as_bytes()));
}

/// nmcli reads a BSSID-looking SSID as a BSSID, and h, he, hel, help as help.
#[test]
fn bssid_and_help_lookalikes_are_refused() {
    for ssid in ["00:00:5E:00:53:01", "00-00-5e-00-53-01", "0:0:5E:0:53:1", "h", "he", "hel", "help"] {
        assert!(refused(ssid.as_bytes()), "{ssid}");
    }
    for ssid in ["helpdesk", "Help", "00:00:5E:00:53", "00:00:5E:00:53:0G", "Maison-Test:01"] {
        assert!(!refused(ssid.as_bytes()), "{ssid}");
    }
}
