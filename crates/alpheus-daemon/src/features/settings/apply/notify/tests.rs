use super::*;
use crate::config::{BarConfig, Raw, finish, set_key};
use alpheus_common::settings::keys::{self, Page};

/// `config` with the one key set, through the checks a `set` runs.
fn with(config: &BarConfig, key: &str, value: &str) -> Result<BarConfig, String> {
    let mut table: toml::Table = toml::from_str(&format!("v = {value}")).unwrap();
    let mut raw = Raw::from_config(config);
    set_key(&mut raw, key, table.remove("v").unwrap())?;
    finish(raw)
}

#[test]
fn timeouts_are_checked_together() {
    let words = BarConfig::from_text("[notifications]\ntimeout_min = 10").unwrap_err();
    let refused = with(&BarConfig::default(), "notifications.timeout_min", "10").unwrap_err();
    assert_eq!(refused, words, "the file's words, on the candidate");
    let raised = with(&BarConfig::default(), "notifications.timeout", "12").unwrap();
    assert_eq!(raised.notifications.timeout, 12);
    assert!(with(&raised, "notifications.timeout_max", "8").is_err(), "max below the bubble time");
}

#[test]
fn dnd_while_sharing_applies_at_the_next_capture() {
    let on = BarConfig::from_text("modules = [\"privacy\", \"notifications\"]").unwrap();
    assert!(!crate::features::notify::sharing_enabled(&on));
    let on = with(&on, "notifications.dnd_while_sharing", "true").unwrap();
    assert!(crate::features::notify::sharing_enabled(&on), "the follow reads the configuration at each capture edge");
    let bare = with(&BarConfig::from_text("modules = [\"clock\"]").unwrap(), "notifications.dnd_while_sharing", "true").unwrap();
    assert!(!crate::features::notify::sharing_enabled(&bare), "the modules it needs are not there");
}

#[test]
fn every_key_of_the_page_has_its_way_in() {
    let center = ["timeout", "timeout_min", "timeout_max", "max_visible", "history", "rules"];
    for key in keys::on_page(Page::Notifications) {
        let way = way_in(key);
        let name = key.path.rsplit('.').next().unwrap();
        let expected = if key.path.starts_with("notifications.") && center.contains(&name) { Way::Center } else { Way::Config };
        assert_eq!(way, expected, "{}", key.path);
    }
}
