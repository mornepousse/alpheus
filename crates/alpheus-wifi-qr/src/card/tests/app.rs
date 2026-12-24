//! Tests of the program around the card: its arguments and its fixed figures (never a real compositor).

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::time::Duration;

use crate::card::qr::app::{CLOSE_AFTER, NAMESPACE, parse_args};

const UUID: &str = "bbbb1111-2222-4333-8444-555555555555";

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
fn close_after_is_two_minutes() {
    assert_eq!(CLOSE_AFTER, Duration::from_secs(120));
    assert_eq!(NAMESPACE, "alpheus-wifi-qr");
}
