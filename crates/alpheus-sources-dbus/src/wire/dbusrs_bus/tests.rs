use super::*;
use crate::bluetooth::bluez;
use crate::busctl_wire::push_reply;
use crate::wire::dbusrs_bus::errors::kind_of;
use crate::wire::dbusrs_bus::replies::MAX_DICTS;
use crate::wire::dbusrs_bus::rules::WIFI_RULES;
use crate::wire::names::PROPERTIES;
use crate::wire::prop::Prop;
use crate::wire::props::busctl;
use alpheus_sources::network::saved::Saved;
use alpheus_sources::network::vpn::vpn_kind::VpnKind;
use alpheus_sources::network::vpn::vpn_profile::VpnProfile;
use alpheus_sources::network::wifi::saved_wifi::SavedWifi;
use dbus::arg::ArgType;
use dbus::strings::BusName;

/// A message carrying a recorded reply, as the service would send it.
fn recorded(json: &str) -> Message {
    let mut m = Message::new_method_call(":1.10", "/", "org.example.Test", "Get").unwrap();
    push_reply(&mut m, json);
    m
}

#[test]
fn every_recorded_reply_decodes_like_busctl() {
    const GET_ALL: [&str; 9] = [
        include_str!("../../../tests/fixtures/dbus-nm-root.json"),
        include_str!("../../../tests/fixtures/dbus-nm-active-10.json"),
        include_str!("../../../tests/fixtures/dbus-nm-active-9.json"),
        include_str!("../../../tests/fixtures/dbus-nm-active-3.json"),
        include_str!("../../../tests/fixtures/dbus-nm-active-2.json"),
        include_str!("../../../tests/fixtures/dbus-upower-display.json"),
        include_str!("../../../tests/fixtures/dbus-upower-bat0.json"),
        include_str!("../../../tests/fixtures/dbus-upower-mouse.json"),
        include_str!("../../../tests/fixtures/dbus-upower-ac.json"),
    ];
    for json in GET_ALL {
        assert_eq!(get_all_reply(&recorded(json)).unwrap(), busctl::get_all(json), "{json}");
    }
    let devices = include_str!("../../../tests/fixtures/dbus-upower-devices.json");
    assert_eq!(paths_reply(&recorded(devices)).unwrap(), busctl::paths(devices));
    let bluez = include_str!("../../../tests/fixtures/dbus-bluez-objects.json");
    let mut expected = busctl::objects(bluez);
    for interfaces in expected.values_mut() {
        interfaces.retain(|i, _| [bluez::ADAPTER, bluez::DEVICE, bluez::BATTERY].contains(&i.as_str()));
    }
    assert_eq!(objects_reply(&recorded(bluez)).unwrap(), expected);
}

#[test]
fn an_array_of_dictionaries_decodes_like_busctl_and_is_capped() {
    let json = include_str!("../../../tests/fixtures/dbus-powerprofiles.json");
    let p = get_all_reply(&recorded(json)).unwrap();
    assert_eq!(p, busctl::get_all(json));
    let names: Vec<&str> = p.dicts("Profiles").iter().filter_map(|d| d.str("Profile")).collect();
    assert_eq!(names, ["power-saver", "balanced", "performance"]);
    let many = format!(
        r#"{{"type":"a{{sv}}","data":[{{"L":{{"type":"aa{{sv}}","data":[{}]}}}}]}}"#,
        vec![r#"{"K":{"type":"u","data":1}}"#; 20].join(",")
    );
    assert_eq!(get_all_reply(&recorded(&many)).unwrap().dicts("L").len(), MAX_DICTS, "capped");
}

#[test]
fn the_power_profiles_rules_name_their_service() {
    let power: Vec<&str> = MATCH_RULES.iter().filter(|(d, _)| *d == Domain::Power).map(|(_, r)| *r).collect();
    assert_eq!(power.len(), 2);
    assert!(power.iter().all(|r| r.contains("'net.hadess.PowerProfiles'")), "{power:?}");
    assert!(power[0].contains("path='/net/hadess/PowerProfiles'") && power[0].contains("member='PropertiesChanged'"), "{power:?}");
    assert!(power[1].contains("member='NameOwnerChanged'"), "{power:?}");
}

#[test]
fn values_converted_to_props() {
    let p = get_all_reply(&recorded(
        r#"{"type":"a{sv}","data":[{"On":{"type":"b","data":true},"N":{"type":"u","data":42},"Y":{"type":"y","data":72},
        "T":{"type":"t","data":1791131213},"Big":{"type":"t","data":18446744073709551615},"P":{"type":"d","data":92.5},
        "S":{"type":"s","data":"MON_WIFI_1"},"O":{"type":"o","data":"/a"},"L":{"type":"ao","data":["/a","/b"]},
        "B":{"type":"ay","data":[77,79]},"V":{"type":"v","data":{"type":"d","data":0.5}},"Strs":{"type":"as","data":["a","b"]}}]}"#,
    ))
    .unwrap();
    assert_eq!(p.0["On"], Prop::Bool(true));
    assert_eq!(p.0["N"], Prop::Int(42));
    assert_eq!(p.0["Y"], Prop::Int(72));
    assert_eq!(p.0["T"], Prop::Int(1_791_131_213));
    assert_eq!(p.0["Big"], Prop::Other, "beyond i64: never read");
    assert_eq!(p.0["P"], Prop::Float(92.5));
    assert_eq!(p.0["S"], Prop::Str("MON_WIFI_1".into()));
    assert_eq!(p.0["O"], Prop::Path("/a".into()));
    assert_eq!(p.0["L"], Prop::Paths(vec!["/a".into(), "/b".into()]));
    assert_eq!(p.0["B"], Prop::Bytes(b"MO".to_vec()));
    assert_eq!(p.0["V"], Prop::Float(0.5), "a variant inside a variant");
    assert_eq!(p.0["Strs"], Prop::Other);
    assert!(get_all_reply(&recorded(r#"{"type":"ao","data":[["/a"]]}"#)).is_err(), "not a dictionary: an error, not empty props");
}

#[test]
fn absent_services_and_objects_are_not_found() {
    for absent in ["ServiceUnknown", "NameHasNoOwner", "UnknownObject", "UnknownMethod"] {
        assert_eq!(kind_of(&format!("org.freedesktop.DBus.Error.{absent}")), io::ErrorKind::NotFound, "{absent}");
    }
    for outage in ["NoReply", "AccessDenied", "Timeout"] {
        assert_eq!(kind_of(&format!("org.freedesktop.DBus.Error.{outage}")), io::ErrorKind::Other, "{outage}");
    }
}

#[test]
fn errors_are_told_by_their_name() {
    let kind = |name: &str| error(dbus::Error::new_custom(name, "text")).kind();
    assert_eq!(kind("org.freedesktop.DBus.Error.UnknownObject"), io::ErrorKind::NotFound);
    assert_eq!(kind("org.freedesktop.DBus.Error.ServiceUnknown"), io::ErrorKind::NotFound);
    assert_eq!(kind("org.freedesktop.DBus.Error.NoReply"), io::ErrorKind::TimedOut, "a silent service: an outage");
    assert_eq!(kind("org.freedesktop.DBus.Error.Disconnected"), io::ErrorKind::UnexpectedEof);
    assert_eq!(kind("org.freedesktop.DBus.Error.FileNotFound"), io::ErrorKind::Other, "no socket: an outage, not an absence");
    assert_eq!(kind("org.freedesktop.DBus.Error.AccessDenied"), io::ErrorKind::Other);
    assert_eq!(kind("org.freedesktop.DBus.Error.InvalidArgs"), io::ErrorKind::InvalidInput, "no such interface on a live object");
    assert_eq!(kind("org.freedesktop.NetworkManager.Settings.PermissionDenied"), io::ErrorKind::PermissionDenied, "not ours");
    assert_eq!(kind("org.freedesktop.DBus.Error.MatchRuleNotFound"), io::ErrorKind::NotFound, "a rule already gone");
    let gone = |name: &str| crate::wire::outage::is_service_gone(&error(dbus::Error::new_custom(name, "text")));
    assert!(gone("org.freedesktop.DBus.Error.ServiceUnknown") && gone("org.freedesktop.DBus.Error.NameHasNoOwner"), "the service gone");
    assert!(!gone("org.freedesktop.DBus.Error.UnknownObject") && !gone("org.freedesktop.DBus.Error.UnknownMethod"), "an object gone");
}

#[test]
fn a_call_to_the_bar_is_answered_with_an_error() {
    let mut call = Message::new_method_call(":1.10", "/", "org.freedesktop.DBus.Peer", "Ping").unwrap();
    call.set_serial(7); // as received: libdbus aborts on a reply to serial 0
    let r = refusal(&call);
    assert_eq!(r.msg_type(), MessageType::Error);
    assert_eq!(r.read1::<&str>().unwrap(), "the bar answers no call");
    assert_eq!(r.get_reply_serial(), Some(7));
}

/// The private-bus test (`tests/dbus_private_bus.rs`,
/// `a_disconnect_mid_call_is_an_outage_never_an_absence`) kills the
/// whole bus mid-call and always observes libdbus complete the pending
/// call with `Disconnected` (measured: sub-millisecond, every run) —
/// already `UnexpectedEof` through `error` alone, so that test cannot
/// by itself prove the `connected` check in `call_error` does anything.
/// This test pins down the specific case the check exists for: a
/// disconnect completing the call with `NoReply` instead (the name a
/// silent-but-alive service's own timeout also uses) must still read
/// back as `UnexpectedEof`, because `connected` is false — never the
/// `TimedOut` that name would otherwise give.
#[test]
fn a_mid_call_disconnect_tagged_no_reply_is_still_unexpected_eof() {
    let e = dbus::Error::new_custom("org.freedesktop.DBus.Error.NoReply", "Connection was disconnected before a reply was received");
    assert_eq!(call_error(e, false).kind(), io::ErrorKind::UnexpectedEof);
}

/// A Wi-Fi profile reads its uuid and the SSID, the
/// security setting never decoded; a wired one, neither Wi-Fi nor VPN, is dropped.
#[test]
fn settings_reply_still_reads_wifi_and_drops_ethernet() {
    let wifi = r#"{"type":"a{sa{sv}}","data":[{"connection":{"id":{"type":"s","data":"Maison-Test"},"uuid":{"type":"s","data":"11111111-2222-4333-8444-555555555555"},"type":{"type":"s","data":"802-11-wireless"}},"802-11-wireless":{"ssid":{"type":"ay","data":[77,97,105,115,111,110,45,84,101,115,116]},"mode":{"type":"s","data":"infrastructure"}},"802-11-wireless-security":{"key-mgmt":{"type":"s","data":"wpa-psk"}},"ipv4":{"method":{"type":"s","data":"auto"}}}]}"#;
    assert_eq!(
        settings_reply(&recorded(wifi)).unwrap(),
        Some(Saved::Wifi(SavedWifi { uuid: "11111111-2222-4333-8444-555555555555".into(), ssid: b"Maison-Test".to_vec() }))
    );
    let wired =
        r#"{"type":"a{sa{sv}}","data":[{"connection":{"uuid":{"type":"s","data":"aaaa"},"type":{"type":"s","data":"802-3-ethernet"}}}]}"#;
    assert_eq!(settings_reply(&recorded(wired)).unwrap(), None);
    assert!(settings_reply(&recorded(r#"{"type":"a{sv}","data":[{}]}"#)).is_err(), "not a{{sa{{sv}}}}: an error");
}

fn vpn_reply(kind: &str, sections: &str) -> Message {
    let json = format!(
        r#"{{"type":"a{{sa{{sv}}}}","data":[{{"connection":{{"id":{{"type":"s","data":"Travail-Test"}},"uuid":{{"type":"s","data":"11111111-2222-4333-8444-555555555555"}},"type":{{"type":"s","data":"{kind}"}},"timestamp":{{"type":"t","data":1700000000}}}}{sections}}}]}}"#
    );
    recorded(&json)
}

fn vpn(m: &Message) -> VpnProfile {
    match settings_reply(m).unwrap() {
        Some(Saved::Vpn(v)) => v,
        other => panic!("not a VPN: {other:?}"),
    }
}

#[test]
fn settings_reply_reads_a_vpn_and_its_secret_flags() {
    let data = |d: &str| {
        format!(
            r#","vpn":{{"service-type":{{"type":"s","data":"org.freedesktop.NetworkManager.openvpn"}},"data":{{"type":"a{{ss}}","data":{d}}}}}"#
        )
    };
    let asked = vpn(&vpn_reply("vpn", &data(r#"{"password-flags":"1","remote":"vpn.example.test"}"#)));
    assert_eq!(
        asked,
        VpnProfile {
            uuid: "11111111-2222-4333-8444-555555555555".into(),
            name: "Travail-Test".into(),
            kind: VpnKind::Plugin,
            last_used: 1700000000,
            asks: true
        }
    );
    assert!(!vpn(&vpn_reply("vpn", &data(r#"{"password-flags":"4"}"#))).asks);
    assert!(!vpn(&vpn_reply("vpn", &data(r#"{"password-flags":"5"}"#))).asks);
    assert!(!vpn(&vpn_reply("vpn", &data(r#"{"remote":"1"}"#))).asks);
    assert!(!vpn(&vpn_reply("vpn", "")).asks);
    assert!(vpn(&vpn_reply("vpn", &data(r#"{"cert-pass-flags":"0","password-flags":"2"}"#))).asks, "any key");
    assert!(vpn(&vpn_reply("vpn", &data(r#"{"a-flags":"2","password-flags":"0"}"#))).asks, "an earlier key still counts");
}

/// Hostile shapes: no panic, no error, and nothing taken for a secret asked.
#[test]
fn settings_reply_survives_hostile_vpn_types() {
    let sections = |s: &str| vpn(&vpn_reply("vpn", s));
    // `data` as a{sv} instead of a{ss}.
    let wrong = r#","vpn":{"data":{"type":"a{sv}","data":{"password-flags":{"type":"u","data":1}}}}"#;
    assert!(!sections(wrong).asks);
    // A non-numeric value, and a negative or oversized one.
    for v in ["abc", "", "-1", "99999999999"] {
        let d = format!(r#","vpn":{{"data":{{"type":"a{{ss}}","data":{{"password-flags":"{v}"}}}}}}"#);
        assert!(!sections(&d).asks, "{v:?}");
    }
    // A string private-key-flags, and a negative one.
    let s = r#","wireguard":{"private-key-flags":{"type":"s","data":"1"}}"#;
    assert!(!vpn(&vpn_reply("wireguard", s)).asks);
    let s = r#","wireguard":{"private-key-flags":{"type":"i","data":-1}}"#;
    assert!(!vpn(&vpn_reply("wireguard", s)).asks);
}

#[test]
fn vpn_data_is_walked_to_256_entries_only() {
    let entries = |n: usize, flag: &str| {
        let mut e: Vec<String> = (0..n).map(|i| format!(r#""k{i}":"v""#)).collect();
        e.push(format!(r#""x-flags":"{flag}""#));
        let d = format!(r#","vpn":{{"data":{{"type":"a{{ss}}","data":{{{}}}}}}}"#, e.join(","));
        vpn(&vpn_reply("vpn", &d)).asks
    };
    assert!(entries(255, "2"), "the 256th entry is read");
    assert!(!entries(256, "2"), "the 257th is not");
}

#[test]
fn settings_reply_reads_wireguard() {
    let key =
        |n: u32| format!(r#","wireguard":{{"private-key-flags":{{"type":"u","data":{n}}},"listen-port":{{"type":"u","data":51820}}}}"#);
    let (zero, two) = (vpn(&vpn_reply("wireguard", &key(0))), vpn(&vpn_reply("wireguard", &key(2))));
    assert_eq!((zero.kind, zero.asks), (VpnKind::WireGuard, false));
    assert!(two.asks);
}

#[test]
fn the_wifi_rules_follow_networkmanager_only() {
    for rule in WIFI_RULES {
        assert!(rule.starts_with("type='signal',sender='org.freedesktop.NetworkManager',"), "{rule}");
    }
    assert!(WIFI_RULES[0].contains("path_namespace='/org/freedesktop/NetworkManager/AccessPoint'"));
    assert!(WIFI_RULES.iter().all(|r| !MATCH_RULES.iter().any(|(_, m)| m == r)), "never among the rules of every session");
}

#[test]
fn message_rejects_an_invalid_path_without_panicking() {
    // "not a path": no leading '/' — `Path::new` rejects it; the old
    // `Into<Path>` conversion would instead unwrap and panic the
    // D-Bus thread.
    let err = message(":1.10", "not a path", Method::GetNameOwner, None).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::Other);
}

#[test]
fn start_service_by_name_names_upower_alone() {
    let m = message(BUS_DRIVER, BUS_DRIVER_PATH, Method::StartServiceByName, Some(UPOWER)).unwrap();
    let (name, flags): (&str, u32) = m.read2().unwrap();
    assert_eq!((name, flags), (UPOWER, 0));
    for other in
        ["org.freedesktop.NetworkManager", "org.bluez", "net.hadess.PowerProfiles", "org.freedesktop.login1", "org.freedesktop.UPower2", ""]
    {
        assert!(message(BUS_DRIVER, BUS_DRIVER_PATH, Method::StartServiceByName, Some(other)).is_err(), "{other}");
    }
    assert!(message(BUS_DRIVER, BUS_DRIVER_PATH, Method::StartServiceByName, None).is_err());
}

#[test]
fn message_builds_get_and_subscribe_for_the_manager_only() {
    let get = message(":1.14", units::PATH, Method::Get, Some(units::PROPERTY)).unwrap();
    assert_eq!(
        (get.destination().as_deref(), get.path().as_deref(), get.interface().as_deref(), get.member().as_deref()),
        (Some(":1.14"), Some(units::PATH), Some(PROPERTIES), Some("Get"))
    );
    assert_eq!(get.read2::<&str, &str>().unwrap(), (units::MANAGER, units::PROPERTY), "the Manager's interface, one property");
    assert!(!get.get_auto_start());
    for (path, arg) in [
        (units::PATH, Some("Environment")),
        (units::PATH, Some("NJobs")),
        (units::PATH, Some("")),
        (units::PATH, None),
        ("/org/freedesktop/systemd1/unit/example_2eservice", Some(units::PROPERTY)),
        ("/", Some(units::PROPERTY)),
    ] {
        assert!(message(":1.14", path, Method::Get, arg).is_err(), "Get {path} {arg:?}");
    }
    let sub = message(":1.14", units::PATH, Method::Subscribe, None).unwrap();
    assert_eq!((sub.interface().as_deref(), sub.member().as_deref()), (Some(units::MANAGER), Some("Subscribe")));
    assert_eq!(sub.iter_init().arg_type(), ArgType::Invalid, "no argument");
    assert!(!sub.get_auto_start());
    for (path, arg) in [("/", None), ("/org/freedesktop/systemd1/unit/x", None), (units::PATH, Some("x"))] {
        assert!(message(":1.14", path, Method::Subscribe, arg).is_err(), "Subscribe {path} {arg:?}");
    }
}

#[test]
fn a_get_reply_is_one_variant_holding_a_u() {
    let reply = |m: Message| m.append1(dbus::arg::Variant(7u32));
    let call = || Message::new_method_call(":1.10", "/", "org.example.Test", "Get").unwrap();
    assert_eq!(u32_reply(&reply(call())).unwrap(), 7);
    assert!(u32_reply(&call().append1(dbus::arg::Variant("text"))).is_err(), "a string is not the count");
    assert!(u32_reply(&call().append1(7u32)).is_err(), "not in a variant");
    assert!(u32_reply(&call()).is_err(), "an empty reply");
}

#[test]
fn the_units_rules_name_their_service() {
    let units: Vec<&str> = MATCH_RULES.iter().filter(|(d, _)| *d == Domain::Units).map(|(_, r)| *r).collect();
    assert_eq!(units.len(), 2);
    assert!(units.iter().all(|r| r.contains("'org.freedesktop.systemd1'")), "{units:?}");
    assert!(units[0].contains("path='/org/freedesktop/systemd1'") && units[0].contains("arg0='org.freedesktop.systemd1.Manager'"));
    assert!(units[0].contains("member='PropertiesChanged'") && units[1].contains("member='NameOwnerChanged'"), "{units:?}");
}

#[test]
fn every_call_is_flagged_no_auto_start() {
    for m in Method::ALL {
        let arg = match m {
            Method::StartServiceByName => Some(UPOWER),
            Method::Get => Some(units::PROPERTY),
            _ => None,
        };
        let path = if matches!(m, Method::Get | Method::Subscribe) { units::PATH } else { "/" };
        assert!(!message(":1.10", path, m, arg).unwrap().get_auto_start(), "{m:?}");
    }
}

fn received(interface: &str, member: &str, path: &str, json_args: &[&str]) -> Signal {
    let mut m = Message::new_signal(path, interface, member).unwrap();
    for a in json_args {
        push_reply(&mut m, a);
    }
    signal(&m)
}

#[test]
fn signals_carry_what_domain_needs() {
    let s = received(
        "org.freedesktop.DBus.Properties",
        "PropertiesChanged",
        "/org/bluez/hci0/dev_AA",
        &[
            r#"{"type":"s","data":["org.bluez.Device1"]}"#,
            r#"{"type":"a{sv}","data":[{"RSSI":{"type":"n","data":-60}}]}"#,
            r#"{"type":"as","data":[["Alias"]]}"#,
        ],
    );
    assert_eq!(
        (s.path.as_str(), s.member.as_str(), s.arg0.as_deref()),
        ("/org/bluez/hci0/dev_AA", "PropertiesChanged", Some("org.bluez.Device1"))
    );
    let mut names = s.names.clone();
    names.sort();
    assert_eq!(names, ["Alias", "RSSI"]);
    let wake =
        received("org.freedesktop.login1.Manager", "PrepareForSleep", "/org/freedesktop/login1", &[r#"{"type":"b","data":[false]}"#]);
    assert!(wake.is_wake());
    let removed = received(
        "org.freedesktop.DBus.ObjectManager",
        "InterfacesRemoved",
        "/",
        &[r#"{"type":"o","data":["/org/bluez/hci0"]}"#, r#"{"type":"as","data":[["org.bluez.Adapter1"]]}"#],
    );
    assert_eq!(removed.names, ["org.bluez.Adapter1"]);
    let added = received(
        "org.freedesktop.DBus.ObjectManager",
        "InterfacesAdded",
        "/",
        &[
            r#"{"type":"o","data":["/org/bluez/hci0/dev_AA"]}"#,
            r#"{"type":"a{sa{sv}}","data":[{"org.bluez.Battery1":{"Percentage":{"type":"y","data":72}}}]}"#,
        ],
    );
    assert_eq!(added.names, ["org.bluez.Battery1"]);
    let owner = received(
        "org.freedesktop.DBus",
        "NameOwnerChanged",
        "/org/freedesktop/DBus",
        &[r#"{"type":"s","data":["org.bluez"]}"#, r#"{"type":"s","data":[""]}"#, r#"{"type":"s","data":[":1.12"]}"#],
    );
    assert_eq!(owner.arg0.as_deref(), Some("org.bluez"));
    let odd = received("org.freedesktop.DBus.Properties", "PropertiesChanged", "/x", &[r#"{"type":"u","data":[42]}"#]);
    assert_eq!((odd.arg0, odd.names.len()), (None, 0), "a body that doesn't parse gives nothing (the signal counts)");
    // Empty or cut bodies (any local process may send the bar a unicast
    // signal): nothing, never a panic of the D-Bus thread.
    let nothing = |s: Signal| (s.arg0, s.names);
    for (interface, member) in [
        ("org.freedesktop.DBus", "NameOwnerChanged"),
        ("org.freedesktop.DBus.Properties", "PropertiesChanged"),
        ("org.freedesktop.DBus.ObjectManager", "InterfacesAdded"),
        ("org.freedesktop.DBus.ObjectManager", "InterfacesRemoved"),
        ("org.freedesktop.login1.Manager", "PrepareForSleep"),
    ] {
        assert_eq!(nothing(received(interface, member, "/x", &[])), (None, vec![]), "{member} with an empty body");
    }
    let cut = received("org.freedesktop.DBus.Properties", "PropertiesChanged", "/x", &[r#"{"type":"s","data":["org.bluez.Device1"]}"#]);
    assert_eq!(nothing(cut), (None, vec![]), "PropertiesChanged with its interface only");
    let cut = received("org.freedesktop.DBus.ObjectManager", "InterfacesAdded", "/", &[r#"{"type":"o","data":["/org/bluez/hci0"]}"#]);
    assert_eq!(nothing(cut), (Some("/org/bluez/hci0".to_string()), vec![]), "InterfacesAdded with its path only");
}

#[test]
fn interfaces_added_and_removed_carry_the_object_path() {
    const DEV: &str = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_10";
    let path = format!(r#"{{"type":"o","data":["{DEV}"]}}"#);
    let added = received(
        "org.freedesktop.DBus.ObjectManager",
        "InterfacesAdded",
        "/",
        &[&path, r#"{"type":"a{sa{sv}}","data":[{"org.bluez.Device1":{"Alias":{"type":"s","data":"Keyboard-Test"}}}]}"#],
    );
    assert_eq!(added.arg0.as_deref(), Some(DEV));
    assert_eq!(added.names, ["org.bluez.Device1"]);
    let removed = received(
        "org.freedesktop.DBus.ObjectManager",
        "InterfacesRemoved",
        "/",
        &[&path, r#"{"type":"as","data":[["org.bluez.Device1"]]}"#],
    );
    assert_eq!(removed.arg0.as_deref(), Some(DEV));
    assert_eq!(removed.names, ["org.bluez.Device1"]);
}

#[test]
fn a_unicast_signal_is_never_heard() {
    let sent = |to: Option<&str>| {
        let mut m = Message::new_signal("/org/bluez/hci0", "org.freedesktop.DBus.ObjectManager", "InterfacesRemoved").unwrap();
        m.set_destination(to.map(|t| BusName::new(t).unwrap()));
        m
    };
    assert!(broadcast(&sent(None)), "a broadcast, which a rule matched, is heard");
    assert!(!broadcast(&sent(Some(":1.77"))), "a signal addressed to us bypassed the rules: dropped");
    assert!(!broadcast(&sent(Some("org.example.Bar"))), "whatever the kind of destination");
}

#[test]
fn empty_replies_are_errors() {
    let empty = Message::new_method_call(":1.10", "/", "org.example.Test", "Get").unwrap();
    assert!(get_all_reply(&empty).is_err());
    assert!(objects_reply(&empty).is_err());
    assert!(paths_reply(&empty).is_err());
}

#[test]
fn paths_reply_requires_ao() {
    // dbus 0.9.12's `Vec<T>::get` stops silently at the first
    // mismatching element: without the signature guard, a reply typed
    // `as` would read back as an empty `Vec<Path>` — "no devices" —
    // instead of the outage it actually is.
    assert!(paths_reply(&recorded(r#"{"type":"as","data":[["x"]]}"#)).is_err());
}
