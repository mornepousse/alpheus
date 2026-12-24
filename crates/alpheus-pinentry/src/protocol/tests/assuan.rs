//! Tests of the Assuan line helpers: unescaping, escaping into a locked buffer, the line limit.

use alpheus_card::secret::{CAPACITY, Secret};

use crate::protocol::assuan::{Line, MAX_LINE, escape_into, parse, unescape};

fn escaped(bytes: &[u8]) -> Option<String> {
    let mut out = Secret::new();
    escape_into(bytes, &mut out).then(|| std::str::from_utf8(out.bytes()).unwrap().to_string())
}

#[test]
fn unescape_decodes_percent_sequences() {
    assert_eq!(unescape("a%0Ab%25"), "a\nb%");
    assert_eq!(unescape("Hello%20you"), "Hello you");
    // A lone or broken escape is kept as it is.
    assert_eq!(unescape("100%"), "100%");
    assert_eq!(unescape("%zz%4"), "%zz%4");
}

#[test]
fn escape_encodes_percent_cr_and_lf_only() {
    assert_eq!(escaped("é%\n\r a".as_bytes()).as_deref(), Some("é%25%0A%0D a"));
}

#[test]
fn escape_round_trip() {
    let pin = "é%\n\r".as_bytes();
    let out = escaped(pin).unwrap();
    assert_eq!(unescape(&out).as_bytes(), pin);
}

#[test]
fn escape_appends_to_what_is_there() {
    let mut out = Secret::new();
    assert!(out.push('D') && out.push(' '));
    assert!(escape_into(b"1%", &mut out));
    assert_eq!(out.bytes(), b"D 1%25");
}

#[test]
fn escape_refuses_overflow() {
    // 200 `%` take 600 bytes escaped: past the buffer.
    assert_eq!(escaped(&[b'%'; 200]), None);
    // The largest plain answer still fits.
    assert!(escaped(&[b'a'; CAPACITY]).is_some());
    assert_eq!(escaped(&[b'a'; CAPACITY + 1]), None);
}

#[test]
fn parse_splits_the_command_from_its_argument() {
    assert!(matches!(parse("SETDESC Hello%20you"), Line::Command { name: "SETDESC", arg: "Hello%20you" }));
    assert!(matches!(parse("GETPIN"), Line::Command { name: "GETPIN", arg: "" }));
    assert!(matches!(parse("CONFIRM --one-button"), Line::Command { name: "CONFIRM", arg: "--one-button" }));
}

#[test]
fn a_line_past_the_limit_is_too_long() {
    let long = format!("SETDESC {}", "a".repeat(MAX_LINE - 7));
    assert_eq!(long.len(), MAX_LINE + 1);
    assert!(matches!(parse(&long), Line::TooLong));
    assert!(matches!(parse(&long[..MAX_LINE]), Line::Command { name: "SETDESC", .. }));
}
