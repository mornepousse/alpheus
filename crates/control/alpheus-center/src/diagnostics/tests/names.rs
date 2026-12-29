//! Tests of the unit and cursor checks.

use crate::diagnostics::names::*;

#[test]
fn an_invalid_unit_is_dropped() {
    for bad in ["--now", "a b.service", "", "nodot", "trailing.", "x.se rvice", "x.ser1", "é.service"] {
        assert!(!valid_unit(bad), "{bad:?}");
    }
    assert!(!valid_unit(&format!("{}.service", "a".repeat(250))), "257 bytes");
    assert!(valid_unit(&format!("{}.mount", "a".repeat(249))), "256 bytes");
    for good in ["-.mount", "example-sync.service", "dev-disk-by\\x2did.device", "user@1000.service", "a:b_c.timer"] {
        assert!(valid_unit(good), "{good:?}");
    }
}

#[test]
fn cursors_are_printable_ascii_without_spaces() {
    assert!(valid_cursor("s=0123;i=1;b=ab;m=1;t=1;x=1"));
    for bad in ["", "a b", "tab\there", "é", "nul\0", "line\n"] {
        assert!(!valid_cursor(bad), "{bad:?}");
    }
    assert!(valid_cursor(&"a".repeat(512)));
    assert!(!valid_cursor(&"a".repeat(513)));
}
