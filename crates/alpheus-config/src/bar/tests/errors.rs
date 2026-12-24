//! A configuration error names its line, and how the screen says it (`screen_text`).

use crate::bar::bar_config::BarConfig;
use crate::bar::errors::screen_text;

#[test]
fn bar_unknown_key_names_its_line() {
    let said = BarConfig::from_text("[clock]\n\nmodles = []\n").unwrap_err();
    assert!(said.starts_with("unknown field `modles`") && said.ends_with(", line 3"), "{said}");
}

/// A `[voice]` section left from before the feature was removed is dropped, and the rest of the
/// file is kept and applied: real settings around it stay, and exactly one error is reported, a
/// fixed sentence with the section's line, never a typo of another section.
#[test]
fn a_voice_section_left_in_the_file_is_dropped_and_the_rest_is_kept() {
    let dir = alpheus_common::temp_path::TempPath::dir("config-voice-left");
    let path = dir.join("bar.toml");
    for voice in ["[voice]\ntts = [\"secret-engine\"]\n", "[voice]\n", "voice = { max_seconds = 30 }\n"] {
        // The section in the middle of the file: what is before it and what is after it both apply.
        let text = format!("height = 30\ntooltips = false\n{voice}\n[clock]\nformat = \"%H:%M:%S\"\n\n[notifications]\nwidth = 41\n");
        std::fs::write(&path, &text).unwrap();
        let (config, warning) = BarConfig::load(&path);
        let kept = BarConfig::from_text(&text.replace(voice, "")).unwrap();
        assert_eq!(config, kept, "{text}");
        assert_eq!((config.height, config.tooltips, config.notifications.width), (30, false, 41), "{text}");
        assert_eq!(config.clock.format, "%H:%M:%S", "{text}");
        assert_ne!(config, BarConfig::default(), "not the defaults");
        let line = text.lines().position(|l| l.starts_with("voice") || l == "[voice]").unwrap() + 1;
        let said = warning.expect("one error");
        assert_eq!(said, format!("bar.toml: the voice feature was removed: delete the [voice] section, line {line}"), "{text}");
        assert!(!said.contains("secret"), "{said}");
        assert_eq!(screen_text(&said), format!("the voice feature was removed: delete the [voice] section, line {line}"));
        // One error and no more: the same answer from `read`, nothing in the notes.
        let (read, removed) = BarConfig::read(&text).unwrap();
        assert_eq!((read.notes.len(), removed.map(|m| format!("bar.toml: {m}"))), (0, Some(said)));
    }
    // Only that section: another unknown one is still an error of the whole file, named with the
    // list of the known ones.
    let other = BarConfig::from_text("[voices]\n").unwrap_err();
    assert!(other.starts_with("unknown field `voices`") && !other.contains("removed"), "{other}");
    std::fs::write(&path, "height = 30\n\n[voices]\n").unwrap();
    let (config, warning) = BarConfig::load(&path);
    assert_eq!(config, BarConfig::default());
    assert!(warning.unwrap().starts_with("bar.toml invalid: unknown field `voices`"));
    // A real error beside the section still costs the file, and is the one that is said.
    std::fs::write(&path, "height = 99\n\n[voice]\n").unwrap();
    let (config, warning) = BarConfig::load(&path);
    assert_eq!(config, BarConfig::default());
    assert!(warning.unwrap().starts_with("bar.toml invalid: height 99"));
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
