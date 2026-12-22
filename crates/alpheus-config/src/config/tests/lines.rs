//! A configuration error names its line, and how the screen says it (`screen_text`).

use super::super::*;

#[test]
fn bar_unknown_key_names_its_line() {
    let said = BarConfig::from_text("[clock]\n\nmodles = []\n").unwrap_err();
    assert!(said.starts_with("unknown field `modles`") && said.ends_with(", line 3"), "{said}");
}

/// A `[voice]` section left from before the feature was removed is a configuration error like any
/// other (its line, the defaults), said in a fixed sentence and never as a typo of another section.
#[test]
fn a_voice_section_left_in_the_file_says_voice_was_removed() {
    for text in
        ["height = 30\n\n[voice]\ntts = [\"secret-engine\"]\n", "height = 30\n\n[voice]\n", "height = 30\n\nvoice = { max_seconds = 30 }\n"]
    {
        let said = BarConfig::from_text(text).unwrap_err();
        assert_eq!(said, "the voice feature was removed: delete the [voice] section, line 3", "{text}");
        assert!(screen_text(&format!("bar.toml invalid: {said}")).contains("voice feature was removed"));
    }
    // Only that section: another unknown one is still named with the list of the known ones.
    let other = BarConfig::from_text("[voices]\n").unwrap_err();
    assert!(other.starts_with("unknown field `voices`") && !other.contains("removed"), "{other}");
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
