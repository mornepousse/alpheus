//! Tests of USBGuard's line format (`usb/mod.rs`): a device line, the quote-aware reading of a hostile
//! name, the checks on ids, the cap on devices and the picker's row. Fictional devices only.

use crate::shield::usb::DEVICES_MAX;
use crate::shield::usb::NAME_CHARS;
use crate::shield::usb::UsbDevice;
use crate::shield::usb::allow_argv;
use crate::shield::usb::parse_blocked;
use crate::shield::usb::picker_line;
use std::fmt::Write as _;

const LINE: &str = r#"12: block id 1234:5678 serial "S1" name "Test Stick" hash "h" parent-hash "p" via-port "1-2" with-interface 08:06:50 with-connect-type "hotplug""#;

fn one(line: &str) -> Option<UsbDevice> {
    parse_blocked(line.as_bytes()).devices.into_iter().next()
}

#[test]
fn a_usbguard_line_is_read() {
    assert_eq!(one(LINE), Some(UsbDevice { id: 12, vid_pid: "1234:5678".into(), name: "Test Stick".into() }));
}

#[test]
fn only_block_lines_count() {
    let out = format!("{}\nheader\n\n3: allow id abcd:0001 name \"Test Keyboard\"\ngarbage: block\n{LINE}\n", "");
    let p = parse_blocked(out.as_bytes());
    assert_eq!(p.devices.len(), 1);
    assert_eq!(p.devices[0].id, 12);
}

#[test]
fn a_serial_cannot_pose_as_the_name() {
    let d = one(r#"7: block id abcd:0001 serial "x\" name \"Fake" name "Test Keyboard" hash "h""#).unwrap();
    assert_eq!(d.name, "Test Keyboard");
    // And with no real name key the serial's text is never taken for one.
    let d = one(r#"7: block id abcd:0001 serial "x\" name \"Fake" hash "h""#).unwrap();
    assert_eq!(d.name, "?");
}

#[test]
fn escapes_are_decoded_only_for_quote_and_backslash() {
    let d = one(r#"7: block id abcd:0001 name "a\\b \"q\" \x07""#).unwrap();
    assert_eq!(d.name, r#"a\b "q" \x07"#);
    assert!(!d.name.chars().any(|c| c.is_control()));
}

#[test]
fn a_hostile_name_is_cleaned_cut_and_never_empty() {
    let d = one("7: block id abcd:0001 name \"a\u{202e}b\u{7}c\u{200b}d\"").unwrap();
    assert_eq!(d.name, "abcd");
    let long = "z".repeat(300);
    let d = one(&format!("7: block id abcd:0001 name \"{long}\"")).unwrap();
    assert_eq!(d.name.chars().count(), NAME_CHARS);
    assert_eq!(one("7: block id abcd:0001 name \"\"").unwrap().name, "?");
    assert_eq!(one("7: block id abcd:0001 name \"\u{202e}\u{7}\"").unwrap().name, "?");
    assert_eq!(one("7: block id abcd:0001 hash \"h\"").unwrap().name, "?");
}

#[test]
fn ids_and_vid_pid_are_checked() {
    assert!(one(r#"99999999999: block id 1234:5678 name "A""#).is_none(), "past u32 and 10 digits");
    assert!(one(r#"4294967296: block id 1234:5678 name "A""#).is_none(), "10 digits past u32");
    assert!(one(r#"12: block id 12:5678 name "A""#).is_none());
    assert!(one(r#"12: block id ABCD:5678 name "A""#).is_none(), "upper case");
    assert!(one(r#"12: block id 1234:5678x name "A""#).is_none());
    assert!(one(r#"00000000012: block id 1234:5678 name "A""#).is_none(), "11 digits, though it fits");
    assert!(one(r#"12: block id gggg:5678 name "A""#).is_none(), "not hex");
    assert!(one(r#"-1: block id 1234:5678 name "A""#).is_none());
    assert_eq!(one(r#"4294967295: block id 1234:5678 name "A""#).unwrap().id, u32::MAX);
}

#[test]
fn a_vendor_and_product_id_is_two_groups_of_exactly_four_hex_digits_around_a_colon() {
    assert!(one(r#"12: block id 12345:5678 name "A""#).is_none(), "five digits for the vendor");
    assert!(one(r#"12: block id 1234:56789 name "A""#).is_none(), "five digits for the product");
    assert!(one(r#"12: block id 12345678 name "A""#).is_none(), "no colon");
    assert!(one(r#"12: block id "1234:5678" name "A""#).is_none(), "a quoted string is not the ids");
}

#[test]
fn only_bare_words_count_as_the_block_and_id_words() {
    assert!(one(r#"12: "block" id 1234:5678 name "A""#).is_none(), "a quoted block");
    assert!(one(r#"12: block "id" 1234:5678 name "A""#).is_none(), "a quoted id");
    assert!(one(r#"12: block ids 1234:5678 name "A""#).is_none(), "another word");
    assert!(one("12: block").is_none(), "nothing after block");
}

#[test]
fn the_name_is_the_quoted_value_right_after_a_bare_name_word() {
    assert_eq!(one(r#"12: block id 1234:5678 serial "name" "Fake""#).unwrap().name, "?", "a quoted name is a value, not the word");
    assert_eq!(one(r#"12: block id 1234:5678 name Fake"#).unwrap().name, "?", "an unquoted value is not a name");
    assert_eq!(one(r#"12: block id 1234:5678 name"#).unwrap().name, "?", "the word name with no value");
}

#[test]
fn invalid_utf8_is_lossy_not_fatal() {
    let mut out = b"7: block id abcd:0001 name \"A".to_vec();
    out.push(0xff);
    out.extend_from_slice(b"B\"\n");
    let p = parse_blocked(&out);
    assert_eq!(p.devices.len(), 1);
}

#[test]
fn at_most_64_devices() {
    let out: String = (0..100).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "{i}: block id 1234:5678 name \"D{i}\"");
        out
    });
    let p = parse_blocked(out.as_bytes());
    assert_eq!(p.devices.len(), DEVICES_MAX);
    assert!(p.more);
    let out: String = (0..64).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "{i}: block id 1234:5678 name \"D{i}\"");
        out
    });
    let p = parse_blocked(out.as_bytes());
    assert_eq!((p.devices.len(), p.more), (64, false));
}

#[test]
fn allow_takes_the_id_as_a_whole_element() {
    let allow = alpheus_common::exec::argv::Argv::fixed(&["pkexec", "/x/helper", "allow", "{id}"]);
    assert_eq!(allow_argv(Some(&allow), 7).unwrap().as_slice(), ["pkexec", "/x/helper", "allow", "7"]);
    assert_eq!(allow_argv(None, 7), None);
}

#[test]
fn the_picker_line_has_the_name_and_ids_but_not_the_device_id() {
    let d = UsbDevice { id: 12, vid_pid: "1234:5678".into(), name: "Test Stick".into() };
    assert_eq!(picker_line(&d), "1234:5678  ·  Test Stick");
    // A name cannot fake the ids: the real ones lead the row.
    let fake = UsbDevice { id: 13, vid_pid: "dead:beef".into(), name: "Evil (1234:5678)".into() };
    assert!(picker_line(&fake).starts_with("dead:beef  ·  "));
}
