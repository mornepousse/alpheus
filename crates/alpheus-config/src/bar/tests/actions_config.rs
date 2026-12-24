//! What a whole `bar.toml` gives for `actions_config.rs`.

use crate::bar::bar_config::BarConfig;

#[test]
fn open_tab_defaults_to_the_managed_window() {
    assert!(BarConfig::default().actions.open_tab.is_empty(), "empty: the managed window");
    assert!(BarConfig::from_text("[actions]\nopen_tab = []").is_ok(), "an explicit empty list is the default");
}
