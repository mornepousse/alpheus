//! Tests of the profile reading and of the payload (anonymised networks).

use alpheus_card::secret::Secret;

use crate::network::key_mgmt::KeyMgmt;
use crate::network::payload::{active_wifi, payload, profile, secret_field, unescape_terse};
use crate::network::profile::Profile;
use crate::network::refusal::Refusal;

fn secret(text: &str) -> Secret {
    let mut s = Secret::new();
    assert!(text.chars().all(|c| s.push(c)));
    s
}

fn lines(ssid: &str, hidden: &str, key_mgmt: &str, psk_flags: &str, wep_flags: &str) -> Vec<u8> {
    format!("{ssid}\n{hidden}\n{key_mgmt}\n{psk_flags}\n{wep_flags}\n").into_bytes()
}

fn wpa(ssid: &str) -> Profile {
    Profile { ssid: ssid.into(), hidden: false, kind: KeyMgmt::Wpa, wep_key: 0 }
}

fn text(p: Result<Secret, Refusal>) -> String {
    match p {
        Ok(s) => String::from_utf8(s.bytes().to_vec()).unwrap(),
        Err(r) => panic!("refused: {r:?}"),
    }
}

fn refused(r: Result<Profile, Refusal>) -> Refusal {
    match r {
        Ok(_) => panic!("shared"),
        Err(r) => r,
    }
}

#[test]
fn escapes_each_special_character() {
    let p = wpa(r#"a\b"c:d;e,f"#);
    let got = text(payload(&p, Some(&secret(r#"p;w,d:"x\"#))));
    assert_eq!(got, r#"WIFI:S:a\\b\"c\:d\;e\,f;T:WPA;P:p\;w\,d\:\"x\\;;"#);
}

#[test]
fn key_mgmt_table() {
    let ok = |key: &str, flags: &str| profile(&lines("Maison-Test", "no", key, flags, "0 (none)")).expect(key);
    for key in ["sae", "wpa-psk", "wpa-none"] {
        let p = ok(key, "0 (none)");
        assert!(p.kind == KeyMgmt::Wpa, "{key}");
        assert_eq!(text(payload(&p, Some(&secret("fake-pass-1234")))), "WIFI:S:Maison-Test;T:WPA;P:fake-pass-1234;;");
    }
    let open = ok("", "");
    assert_eq!(text(payload(&open, None)), "WIFI:S:Maison-Test;T:nopass;;");
    let wep = profile(&lines("Maison-Test", "no", "none", "", "0 (none)")).unwrap();
    assert_eq!(text(payload(&wep, Some(&secret("abcde")))), "WIFI:S:Maison-Test;T:WEP;P:abcde;;");
    let hidden = Profile { hidden: true, ..wpa("Maison-Test") };
    assert_eq!(text(payload(&hidden, Some(&secret("x")))), "WIFI:S:Maison-Test;T:WPA;P:x;H:true;;");
    let shown = profile(&lines("Maison-Test", "yes", "wpa-psk", "0 (none)", "")).unwrap();
    assert!(shown.hidden);
}

#[test]
fn refusals() {
    let by = |key: &str| refused(profile(&lines("Maison-Test", "no", key, "0 (none)", "0 (none)")));
    assert_eq!(by("owe"), Refusal::EnhancedOpen);
    for key in ["wpa-eap", "wpa-eap-suite-b-192", "ieee8021x", "foo"] {
        assert_eq!(by(key), Refusal::Enterprise, "{key}");
    }
    for flags in ["1 (agent-owned)", "2 (not saved)", "3 (agent-owned, not saved)"] {
        assert_eq!(refused(profile(&lines("Maison-Test", "no", "wpa-psk", flags, "0 (none)"))), Refusal::NotStored, "{flags}");
        assert_eq!(refused(profile(&lines("Maison-Test", "no", "none", "0 (none)", flags))), Refusal::NotStored, "wep {flags}");
    }
    assert!(
        profile(&lines("Maison-Test", "no", "wpa-psk", "4 (not required)", "1 (agent-owned)")).is_ok(),
        "the other kind's flags do not count"
    );
    assert!(profile(&lines("Maison-Test", "no", "wpa-psk", "0 (none)", "0 (none)")).is_ok());
    assert_eq!(refused(profile(&lines("Maison\u{7}-Test", "no", "wpa-psk", "0 (none)", ""))), Refusal::BadName);
    assert_eq!(refused(profile(b"Maison-\xff\n")), Refusal::BadName);
    assert_eq!(refused(profile(&lines("", "no", "wpa-psk", "0 (none)", ""))), Refusal::BadName);
    assert_eq!(refused(profile(b"Maison-Test\n")), Refusal::NoState, "too few lines");
}

#[test]
fn an_empty_secret_is_no_code() {
    let p = wpa("Maison-Test");
    assert!(matches!(payload(&p, Some(&Secret::new())), Err(Refusal::NoSecret)));
    assert!(matches!(payload(&p, None), Err(Refusal::NoSecret)));
}

#[test]
fn an_ssid_holding_a_colon_is_unescaped() {
    assert_eq!(unescape_terse(r"Caf\:e-Test"), "Caf:e-Test");
    assert_eq!(unescape_terse(r"a\\b\:c\x"), r"a\b:c\x");
    let p = profile(&lines(r"Caf\:e-Test", "no", "wpa-psk", "0 (none)", "")).unwrap();
    assert_eq!(p.ssid, "Caf:e-Test");
}

#[test]
fn active_wifi_picks_the_first_wireless_line() {
    let out = b"aaaa1111-2222-4333-8444-555555555555:802-3-ethernet\nbbbb1111-2222-4333-8444-555555555555:802-11-wireless\ncccc1111-2222-4333-8444-555555555555:802-11-wireless\n";
    assert_eq!(active_wifi(out).as_deref(), Some("bbbb1111-2222-4333-8444-555555555555"));
    assert_eq!(active_wifi(b"aaaa1111-2222-4333-8444-555555555555:802-3-ethernet\n"), None);
    assert_eq!(active_wifi(b"-x:802-11-wireless\n"), None, "an invalid uuid is no uuid");
    assert_eq!(active_wifi(b"not a uuid:802-11-wireless\n"), None);
}

#[test]
fn each_refusal_says_its_text() {
    assert_eq!(Refusal::Enterprise.message(), "Enterprise networks cannot be shared by QR code");
    assert_eq!(Refusal::EnhancedOpen.message(), "Enhanced Open networks cannot be shared by QR code");
    assert_eq!(Refusal::NotStored.message(), "The password is not stored here: no QR code is possible");
    assert_eq!(Refusal::BadName.message(), "This network's name cannot be put in a QR code");
    assert_eq!(Refusal::NoSecret.message(), "Could not read the password");
    assert_eq!(Refusal::NoNmcli.message(), "Could not run nmcli");
    assert_eq!(Refusal::NoState.message(), "Could not read the Wi-Fi state");
    assert_eq!(Refusal::Unsupported.message(), "WEP passphrases cannot be shared by QR code");
    assert_eq!(Refusal::NotConnected.message(), "Not connected to a Wi-Fi network");
}

#[test]
fn the_secret_field_follows_the_kind() {
    assert_eq!(secret_field(KeyMgmt::None, 0), None);
    assert_eq!(secret_field(KeyMgmt::Wep, 0), Some("802-11-wireless-security.wep-key0"));
    assert_eq!(secret_field(KeyMgmt::Wpa, 0), Some("802-11-wireless-security.psk"));
}

#[test]
fn a_wep_profile_reads_the_key_it_transmits_with() {
    // wep-tx-keyidx names which of the four keys is in use: the code must carry that one.
    let at = |idx: &str| profile(format!("Maison-Test\nno\nnone\n\n0 (none)\n{idx}\n1 (key)\n").as_bytes());
    assert_eq!(at("").unwrap().wep_key, 0, "unset is the first key");
    for (idx, field) in [("0", "wep-key0"), ("1", "wep-key1"), ("2", "wep-key2"), ("3", "wep-key3")] {
        let p = at(idx).unwrap();
        assert_eq!(secret_field(KeyMgmt::Wep, p.wep_key), Some(format!("802-11-wireless-security.{field}").as_str()));
    }
    assert_eq!(refused(at("4")), Refusal::NoState);
    assert_eq!(refused(at("x")), Refusal::NoState);
    // The index of a WPA profile is none of its business.
    assert!(profile(&lines("Maison-Test", "no", "wpa-psk", "0 (none)", "")).is_ok());
}

#[test]
fn an_open_network_prints_only_the_wireless_lines() {
    // nmcli prints a field only when its setting exists: no security setting, two lines.
    let p = profile(b"Maison-Test\nno\n").expect("an open network");
    assert!(p.kind == KeyMgmt::None);
    assert_eq!(refused(profile(b"Maison-Test\n")), Refusal::NoState, "a short read");
}

#[test]
fn a_wep_passphrase_is_not_encoded() {
    // A passphrase key type derives the key by MD5: the stored text is not the key a phone needs, and
    // a code carrying it would join nothing (never a wrong password).
    let wep = |kind: &str| profile(format!("Maison-Test\nno\nnone\n\n0 (none)\n0\n{kind}\n").as_bytes());
    assert_eq!(refused(wep("2 (passphrase)")), Refusal::Unsupported);
    assert!(wep("1 (key)").is_ok());
    assert!(wep("0 (unknown)").is_ok());
    assert!(wep("").is_ok(), "an unset type");
    // The type of a WEP-less profile is none of its business.
    assert!(profile(b"Maison-Test\nno\nwpa-psk\n0 (none)\n\n\n2 (passphrase)\n").is_ok());
}
