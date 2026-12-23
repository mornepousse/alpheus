//! Tests of the card's driver: what it shows for a code, an open network and a refusal, and that
//! every way out exits (never a real compositor).

use std::os::unix::ffi::OsStringExt;

use alpheus_card::card::body::Body;
use alpheus_card::input::action::Action;
use alpheus_card::input::field::Field;
use alpheus_card::secret::Secret;

use super::*;
use crate::payload::{KeyMgmt, Profile};

const UUID: &str = "bbbb1111-2222-4333-8444-555555555555";

fn secret(text: &str) -> Secret {
    let mut s = Secret::new();
    assert!(text.chars().all(|c| s.push(c)));
    s
}

fn code(kind: KeyMgmt, password: Option<&str>) -> Qr {
    let profile = Profile { ssid: "Maison-Test".into(), hidden: false, kind, wep_key: 0 };
    let secret = password.map(secret);
    let payload = crate::payload::payload(&profile, secret.as_ref()).expect("a payload");
    Qr::new(Read::Code { profile, payload, secret })
}

fn args(items: &[&str]) -> impl Iterator<Item = OsString> {
    items.iter().map(OsString::from).collect::<Vec<_>>().into_iter()
}

#[test]
fn parse_args_takes_only_a_valid_uuid() {
    assert_eq!(parse_args(args(&[])), Ok(None));
    assert_eq!(parse_args(args(&["--uuid", UUID])), Ok(Some(UUID.to_string())));
    for bad in [&["--uuid"][..], &["--uuid", "-x"], &["--uuid", "../etc"], &["--uuid", UUID, "extra"], &["-x"], &[UUID]] {
        assert_eq!(parse_args(args(bad)), Err(()), "{bad:?}");
    }
    assert_eq!(parse_args([OsString::from("--uuid"), OsString::from_vec(vec![0xff])].into_iter()), Err(()), "not UTF-8");
}

#[test]
fn the_view_of_a_code() {
    let qr = code(KeyMgmt::Wpa, Some("fake-pass-1234"));
    let field = Field::new();
    let view = qr.view(&field);
    assert_eq!((view.title, view.message, view.keys), ("Wi-Fi QR code", "", KEYS));
    let Body::Picture(p) = view.body else { panic!("a picture body") };
    assert!(p.picture.is_some());
    assert_eq!(p.pairs, [("Network", "Maison-Test".to_string()), ("Password", "fake-pass-1234".to_string())]);
}

#[test]
fn the_view_of_an_open_network() {
    let qr = code(KeyMgmt::None, None);
    let field = Field::new();
    let view = qr.view(&field);
    assert_eq!(view.message, "Open network, no password");
    let Body::Picture(p) = view.body else { panic!("a picture body") };
    assert!(p.picture.is_some());
    assert_eq!(p.pairs, [("Network", "Maison-Test".to_string())]);
}

#[test]
fn the_view_of_a_refusal() {
    let qr = Qr::new(Read::Refused(Refusal::Enterprise));
    let field = Field::new();
    let view = qr.view(&field);
    assert_eq!(view.message, "Enterprise networks cannot be shared by QR code");
    let Body::Picture(p) = view.body else { panic!("a picture body") };
    assert!(p.picture.is_none() && p.pairs.is_empty());
}

#[test]
fn every_way_out_exits() {
    let mut qr = code(KeyMgmt::Wpa, Some("fake-pass-1234"));
    let mut field = Field::new();
    // Enter, Esc and `q` reach the driver as Submit or Cancel (`shell::action_of`).
    assert_eq!(qr.action(Action::Submit, &mut field), Next::Exit(0));
    assert_eq!(qr.action(Action::Cancel, &mut field), Next::Exit(0));
    assert_eq!(qr.action(Action::Redraw, &mut field), Next::Stay);
    assert!(qr.clicks());
    assert_eq!(qr.click(), Next::Exit(0));
    assert_eq!(qr.expired(), Next::Exit(0));
}

#[test]
fn close_after_is_two_minutes() {
    assert_eq!(CLOSE_AFTER, Duration::from_secs(120));
    assert_eq!(NAMESPACE, "alpheus-wifi-qr");
}

#[test]
fn the_password_text_is_wiped_when_the_card_goes() {
    let mut qr = code(KeyMgmt::Wpa, Some("fake-pass-1234"));
    let at = qr.pairs[1].1.as_ptr();
    qr.wipe();
    assert!(qr.pairs.iter().all(|(_, v)| v.bytes().all(|b| b == 0)));
    assert_eq!(qr.pairs[1].1.as_ptr(), at, "wiped in place");
}
