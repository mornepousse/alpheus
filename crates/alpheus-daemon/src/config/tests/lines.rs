//! A configuration error names its line, and how the screen says it (`screen_text`).

use super::super::*;

#[test]
fn bar_unknown_key_names_its_line() {
    let said = BarConfig::from_text("[clock]\n\nmodles = []\n").unwrap_err();
    assert!(said.starts_with("unknown field `modles`") && said.ends_with(", line 3"), "{said}");
}

#[test]
fn bar_value_error_names_its_line_without_the_value() {
    let said = BarConfig::from_text("\n[notifications]\nwidth = \"secret\"\n").unwrap_err();
    assert!(said.ends_with(", line 3") && !said.contains("secret"), "{said}");
}

#[test]
fn bar_parse_error_names_its_line() {
    let said = BarConfig::from_text("height = 30\nwidth = \n").unwrap_err();
    assert!(said.ends_with(", line 2"), "{said}");
}

#[test]
fn screen_text_cuts_the_expected_list_and_keeps_the_line() {
    assert_eq!(screen_text("bar.toml invalid: unknown field `modles`, expected one of `a`, `b`, line 4"), "unknown field `modles`, line 4");
    assert_eq!(screen_text("bar.toml invalid: unknown field `modles`, expected one of `a`, `b`"), "unknown field `modles`");
    assert_eq!(screen_text("bar.toml unreadable: permission denied"), "unreadable: permission denied");
    // A short expectation is what helps fix the value: kept.
    assert_eq!(
        screen_text("bar.toml invalid: invalid type: string \"…\", expected a boolean, line 3"),
        "invalid type: string \"…\", expected a boolean, line 3"
    );
    assert_eq!(
        screen_text("bar.toml invalid: unknown field `bogus`, expected `open_tab` or `resources`, line 2"),
        "unknown field `bogus`, expected `open_tab` or `resources`, line 2"
    );
    assert_eq!(screen_text("launcher.toml invalid: rows: 0 out of range, line 2"), "rows: 0 out of range, line 2");
}
