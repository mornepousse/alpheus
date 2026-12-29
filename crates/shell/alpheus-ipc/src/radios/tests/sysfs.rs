//! Tests of the two checks the sysfs readers share.

use crate::radios::sysfs::*;

#[test]
fn a_name_is_plain_or_not() {
    for ok in ["panel", "rfkill0", "input3::kbd_backlight"] {
        assert!(plain(ok), "{ok:?}");
    }
    for bad in ["", ".", "..", "a/b", "../x", "a\0b", "a\nb"] {
        assert!(!plain(bad), "{bad:?}");
    }
}

#[test]
fn a_level_is_a_small_integer_or_nothing() {
    assert_eq!(parse_level("19393\n"), Some(19393));
    assert_eq!(parse_level(" 7 "), Some(7));
    assert_eq!(parse_level("4294967295"), Some(u32::MAX));
    for bad in ["", "\n", "-1", "+5", "12a", "1 2", "4294967296", "12345678901", "１２"] {
        assert_eq!(parse_level(bad), None, "{bad:?}");
    }
}
