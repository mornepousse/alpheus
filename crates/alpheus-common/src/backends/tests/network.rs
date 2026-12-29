//! Tests of the network through `nmcli`: its terse outputs read, the exact commands.

use crate::backends::network::connection::Connection;
use crate::backends::network::nm_cli::*;
use crate::backends::network::vpn_profile::VpnProfile;
use crate::backends::network::wifi::enter::Enter;
use crate::backends::network::wifi::enter_owned::WifiEnterOwned;
use crate::backends::network::wifi::security::WifiSecurity;
use crate::backends::network::wifi::{SAVED_MAX, WIFI_MAX, WifiNetwork};
use crate::backends::network::*;
use crate::exec::fake::FakeExecutor;
use std::fmt::Write as _;
use std::sync::Arc;

const ACTIVE: &str = include_str!("../../../../alpheus-ipc/tests/fixtures/nmcli-active.txt");

#[test]
fn splits_with_escapes() {
    assert_eq!(split_terse(r"a\:b:c\\d:e"), vec!["a:b", r"c\d", "e"]);
    assert_eq!(split_terse("alone"), vec!["alone"]);
}

#[test]
fn real_active_connections_without_loopback() {
    let c = parse_active(ACTIVE).unwrap();
    assert_eq!(c.len(), 4);
    assert_eq!(c[0], Connection { name: "Wired connection 1".into(), kind: "Ethernet".into(), device: "enp0s0u1u2i10".into() });
    assert_eq!(c[1].kind, "Wi-Fi");
    assert_eq!(c[1].name, "MON_WIFI_1");
    assert_eq!(c[2].kind, "WireGuard");
}

#[test]
fn badly_formatted_line() {
    assert!(parse_active("just:two\n").unwrap().is_empty(), "a malformed line is skipped, not the whole list");
    let c = parse_active("a\nb:wifi\nok:802-11-wireless:wlan0\n").unwrap();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].name, "ok");
}

#[test]
fn radio() {
    assert_eq!(parse_radio("enabled\n"), Ok(true));
    assert_eq!(parse_radio("disabled\n"), Ok(false));
    assert!(parse_radio("activé\n").is_err());
}

#[test]
fn exact_commands() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("nmcli -t radio wifi", "enabled\n");
    f.ok("nmcli -t -f NAME,TYPE,DEVICE connection show --active", ACTIVE);
    f.ok("nmcli radio wifi off", "");
    let n = NmCli::new(f);
    let st = n.status().unwrap();
    assert!(st.wifi_enabled);
    assert_eq!(st.active.len(), 4);
    n.set_wifi(false).unwrap();
}

const U1: &str = "11111111-2222-4333-8444-555555555555";
const U2: &str = "11111111-2222-4333-8444-666666666666";

#[test]
fn vpn_profiles_are_parsed_bounded_and_ordered() {
    let out =
        format!("work-vpn:{U1}:vpn:no\nWired connection 1:{U2}:802-3-ethernet:yes\nwg\\:home:{U2}:wireguard:yes\nbad:not a uuid:vpn:no\n");
    let v = parse_vpn(&out).unwrap();
    assert_eq!(
        v,
        vec![
            VpnProfile { name: "wg:home".into(), uuid: U2.into(), active: true },
            VpnProfile { name: "work-vpn".into(), uuid: U1.into(), active: false },
        ],
        "the Ethernet profile and the one without a uuid are dropped, the active one first, `:` unescaped"
    );
    let many: String = (0..20).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "vpn-{i:02}:11111111-2222-4333-8444-5555555555{i:02}:vpn:no");
        out
    });
    let v = parse_vpn(&many).unwrap();
    assert_eq!(v.len(), VPN_MAX);
    assert_eq!(v[15].name, "vpn-15");
    assert!(parse_vpn("only:two\n").unwrap().is_empty());
    let v = parse_vpn("x\n:y\n\nwork:11111111-2222-4333-8444-555555555555:vpn:no\n").unwrap();
    assert_eq!(v.len(), 1, "the two halves of a name with a newline are skipped, the rest stays");
}

#[test]
fn enter_brings_a_profile_up_or_down() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("nmcli -t -f NAME,UUID,TYPE,ACTIVE connection show", &format!("work-vpn:{U1}:vpn:no\n"));
    f.ok(&format!("nmcli connection up uuid {U1}"), "");
    f.ok(&format!("nmcli connection down uuid {U1}"), "");
    let n = NmCli::new(f.clone());
    assert_eq!(n.vpn_profiles().unwrap().len(), 1);
    n.vpn_set(U1, true).unwrap();
    n.vpn_set(U1, false).unwrap();
    assert!(n.vpn_set("-x", true).is_err(), "never a name that looks like an option");
    assert_eq!(
        f.calls(),
        [
            "nmcli -t -f NAME,UUID,TYPE,ACTIVE connection show".to_string(),
            format!("nmcli connection up uuid {U1}"),
            format!("nmcli connection down uuid {U1}"),
        ]
    );
}

const LIST: &str = "\
 :home-5g:40:WPA2\n\
*:home-5g:72:WPA2\n\
 :cafe-guest:55:--\n\
 :cafe-guest:80:--\n\
 ::90:WPA2\n\
 :work-eap:60:WPA2 802.1X\n\
 :a\\:b\\\\c:30:WPA3\n\
 :-x:20:--\n";
const PROFILES: &str = "11111111-2222-4333-8444-000000000001:802-3-ethernet\n11111111-2222-4333-8444-000000000002:802-11-wireless\n11111111-2222-4333-8444-000000000003:vpn\n";
const LIST_LINE: &str = "nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY device wifi list --rescan no";
const UUID_HOME: &str = "11111111-2222-4333-8444-000000000002";

fn wifi_fake() -> Arc<FakeExecutor> {
    let f = Arc::new(FakeExecutor::new());
    f.ok(LIST_LINE, LIST);
    f.ok("nmcli -t -f UUID,TYPE connection show", PROFILES);
    f.ok(&format!("nmcli -g 802-11-wireless.ssid connection show uuid {UUID_HOME}"), "home-5g\n");
    f
}

/// An SSID with a newline splits its row in two lines: neither half, nor an SSID with another
/// control character, blanks the list.
#[test]
fn a_hostile_ssid_does_not_blank_the_wifi_list() {
    let f = Arc::new(FakeExecutor::new());
    f.ok(LIST_LINE, " :good:60:WPA2\n :x\ny:50:WPA2\n :tab\there:40:--\n :ok2:30:--\n");
    f.ok("nmcli -t -f UUID,TYPE connection show", "");
    let v = NmCli::new(f).wifi_list().unwrap();
    let names: Vec<&[u8]> = v.iter().map(|w| w.ssid.as_slice()).collect();
    assert_eq!(names, [b"good".as_slice(), b"ok2"]);
}

#[test]
fn wifi_list_is_one_row_per_ssid_bounded_and_ordered() {
    let n = NmCli::new(wifi_fake());
    let v = n.wifi_list().unwrap();
    let names: Vec<String> = v.iter().map(|w| String::from_utf8(w.ssid.clone()).unwrap()).collect();
    // The connected, saved network first, then by signal; the hidden one (no SSID) is dropped.
    assert_eq!(names, ["home-5g", "cafe-guest", "work-eap", "a:b\\c", "-x"]);
    assert_eq!((v[0].signal, v[0].active, v[0].saved.as_deref()), (72, true, Some(UUID_HOME)), "the strongest of the two");
    assert_eq!((v[1].signal, v[1].security, v[1].saved.clone()), (80, WifiSecurity::Open, None));
    assert_eq!(v[2].security, WifiSecurity::Other, "802.1X is not a password network");
    assert_eq!(v[3].security, WifiSecurity::Psk);
    // 40 networks and 20 saved profiles: at most 32 networks, at most 16 profile reads.
    let many: String = (0..40).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, " :net-{i:02}:{}:WPA2", 10 + i);
        out
    });
    let profiles: String = (0..20).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "11111111-2222-4333-8444-0000000001{i:02}:802-11-wireless");
        out
    });
    let f = Arc::new(FakeExecutor::new());
    f.ok(LIST_LINE, &many);
    f.ok("nmcli -t -f UUID,TYPE connection show", &profiles);
    f.ok("nmcli -g 802-11-wireless.ssid connection show uuid 11111111-2222-4333-8444-000000000100", "net-00\n");
    let v = NmCli::new(f.clone()).wifi_list().unwrap();
    assert_eq!(v.len(), WIFI_MAX);
    assert_eq!(f.calls().iter().filter(|c| c.starts_with("nmcli -g 802-11-wireless.ssid")).count(), SAVED_MAX);
}

#[test]
fn an_escaped_ssid_reaches_nmcli_whole() {
    let f = wifi_fake();
    let n = NmCli::new(f.clone());
    let v = n.wifi_list().unwrap();
    let escaped = v.iter().find(|w| w.ssid == b"a:b\\c").expect("the terse escapes are undone");
    assert!(matches!(escaped.enter(), Enter::Ask(ref s) if s == "a:b\\c"));
    // An open network with such a name is one argv element.
    let open = WifiNetwork { ssid: b"a:b\\c".to_vec(), signal: 50, security: WifiSecurity::Open, saved: None, active: false };
    let Enter::Run(e) = open.enter() else { panic!("an open network runs") };
    f.ok("nmcli device wifi connect a:b\\c", "");
    n.wifi_enter(&e).unwrap();
    assert_eq!(e.argv(), ["nmcli", "device", "wifi", "connect", "a:b\\c"]);
    // A name that looks like an option is refused as the panel refuses it, and never split.
    let dash = v.iter().find(|w| w.ssid == b"-x").unwrap();
    assert!(matches!(dash.enter(), Enter::Unsupported));
    assert_eq!(WifiEnterOwned::Open { ssid: "-x".into() }.argv().last().map(String::as_str), Some("-x"));
    // Not UTF-8 (as bytes, or as the executor's lossy conversion leaves it): no action.
    for ssid in [vec![0x43, 0x61, 0x66, 0xE9], "caf\u{FFFD}".as_bytes().to_vec()] {
        let w = WifiNetwork { ssid, signal: 50, security: WifiSecurity::Open, saved: None, active: false };
        assert!(matches!(w.enter(), Enter::Unsupported));
    }
}

#[test]
fn each_kind_of_network_has_the_panels_enter() {
    let mk = |security, saved: Option<&str>, active| WifiNetwork {
        ssid: b"home-5g".to_vec(),
        signal: 50,
        security,
        saved: saved.map(String::from),
        active,
    };
    let line = |n: WifiNetwork| match n.enter() {
        Enter::Run(e) => e.argv().join(" "),
        Enter::Ask(s) => format!("ask {s}"),
        Enter::Unsupported => "unsupported".into(),
        Enter::Nothing => "nothing".into(),
    };
    assert_eq!(line(mk(WifiSecurity::Psk, Some(U1), true)), format!("nmcli connection down uuid {U1}"));
    assert_eq!(line(mk(WifiSecurity::Psk, None, true)), "nothing");
    assert_eq!(line(mk(WifiSecurity::Psk, Some(U1), false)), format!("nmcli connection up uuid {U1}"));
    assert_eq!(line(mk(WifiSecurity::Open, None, false)), "nmcli device wifi connect home-5g");
    assert_eq!(line(mk(WifiSecurity::Psk, None, false)), "ask home-5g");
    assert_eq!(line(mk(WifiSecurity::Other, None, false)), "unsupported");
}

#[test]
fn the_portal_state_is_read_from_the_connectivity() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("nmcli -t -f CONNECTIVITY general", "portal\n");
    assert_eq!(NmCli::new(f.clone()).portal(), Ok(true));
    f.ok("nmcli -t -f CONNECTIVITY general", "full\n");
    assert_eq!(NmCli::new(f).portal(), Ok(false));
}

#[test]
fn a_rescan_is_one_request_and_only_with_the_radio_on() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("nmcli -t radio wifi", "disabled\n");
    NmCli::new(f.clone()).rescan().unwrap();
    assert_eq!(f.calls(), ["nmcli -t radio wifi"]);
    f.ok("nmcli -t radio wifi", "enabled\n");
    f.ok("nmcli device wifi rescan", "");
    NmCli::new(f.clone()).rescan().unwrap();
    assert_eq!(f.calls()[1..], ["nmcli -t radio wifi", "nmcli device wifi rescan"]);
    // The list itself never rescans.
    assert!(LIST_LINE.ends_with("--rescan no"));
}

#[test]
fn uuids_are_checked_before_any_use() {
    assert!(valid_uuid("11111111-2222-4333-8444-555555555555"));
    for bad in ["", "-1111", "1111 2222", "1111;rm", "g111", &"a".repeat(65)] {
        assert!(!valid_uuid(bad), "{bad:?}");
    }
}

const TWO_SAVED: &str = "11111111-2222-4333-8444-000000000001:802-11-wireless\n11111111-2222-4333-8444-000000000002:802-11-wireless\n";
const SECOND: &str = "nmcli -g 802-11-wireless.ssid connection show uuid 11111111-2222-4333-8444-000000000002";

fn fake() -> Arc<FakeExecutor> {
    let f = Arc::new(FakeExecutor::new());
    f.ok("nmcli -t -f UUID,TYPE connection show", TWO_SAVED);
    f
}

#[test]
fn saved_profiles_none_of_which_can_be_read_are_an_error() {
    assert!(NmCli::new(fake()).saved_profiles().is_err(), "a known network would look new");
}

#[test]
fn one_unreadable_profile_is_left_out() {
    let f = fake();
    f.ok(SECOND, "home-5g\n");
    let saved = NmCli::new(f).saved_profiles().unwrap();
    assert_eq!(saved, [("11111111-2222-4333-8444-000000000002".to_string(), b"home-5g".to_vec())]);
}

#[test]
fn no_saved_wifi_profile_is_no_error() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("nmcli -t -f UUID,TYPE connection show", "");
    assert_eq!(NmCli::new(f).saved_profiles(), Ok(Vec::new()));
}
