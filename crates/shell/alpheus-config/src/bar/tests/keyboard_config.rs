//! What a whole `bar.toml` gives for `keyboard_config.rs`.

use crate::bar::bar_config::BarConfig;
use crate::modules::keyboard_config::KeyboardConfig;

#[test]
fn keyboard_defaults() {
    let d = KeyboardConfig::default();
    assert_eq!((d.short, d.show_mode), (true, true));
    assert_eq!(BarConfig::default().keyboard, d);
    assert_eq!(BarConfig::from_text("height = 22").unwrap().keyboard, d, "absent: defaults");
    let c = BarConfig::from_text("[keyboard]\nshort = false\nshow_mode = false\n").unwrap();
    assert_eq!((c.keyboard.short, c.keyboard.show_mode), (false, false));
}

#[test]
fn keyboard_unknown_key_is_invalid() {
    let e = BarConfig::from_text("[keyboard]\nshow_locks = true\n").unwrap_err();
    assert!(e.contains("show_locks"), "{e}");
}
