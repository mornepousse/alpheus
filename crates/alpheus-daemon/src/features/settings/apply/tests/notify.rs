use crate::features::settings::apply::notify::{Way, way_in};
use crate::features::settings::class::restarts;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::settings::keys;
use alpheus_common::settings::keys::page::Page;
use alpheus_config::bar::{
    bar_config::BarConfig,
    keys::set_key,
    raw::{Raw, finish},
};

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
    assert!(!crate::features::dnd::sharing_enabled(&on));
    let on = with(&on, "notifications.dnd_while_sharing", "true").unwrap();
    assert!(crate::features::dnd::sharing_enabled(&on), "the follow reads the configuration at each capture edge");
    let bare = with(&BarConfig::from_text("modules = [\"clock\"]").unwrap(), "notifications.dnd_while_sharing", "true").unwrap();
    assert!(!crate::features::dnd::sharing_enabled(&bare), "the modules it needs are not there");
}

#[test]
fn failed_notify_applies_at_the_next_rise() {
    let both = BarConfig::from_text("modules = [\"failed\", \"notifications\"]").unwrap();
    assert!(!alpheus_notify::failed::notice_wanted(&both));
    let on = with(&both, "failed.notify", "true").unwrap();
    assert!(alpheus_notify::failed::notice_wanted(&on), "the notice reads the configuration at each rise");
    assert_eq!(way_in(keys::key("failed.notify").unwrap()), Way::Config);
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

const OSD_ON: &str = "modules = [\"osd\", \"bluetooth\"]\n[osd]\nkinds = [\"volume\"]";

#[test]
fn osd_timeout_applies_at_the_next_pill() {
    let c = BarConfig::default();
    assert_eq!(alpheus_status::osd::display::timeout(&c.osd), std::time::Duration::from_millis(1300));
    let c = with(&c, "osd.timeout_ms", "3000").unwrap();
    assert_eq!(alpheus_status::osd::display::timeout(&c.osd), std::time::Duration::from_millis(3000), "the pill reads it as it opens");
    assert!(with(&c, "osd.timeout_ms", "10").is_err(), "the file's range");
}

#[test]
fn a_kind_with_its_source_running_applies_in_place() {
    let before = BarConfig::from_text(OSD_ON).unwrap();
    let after = with(&before, "osd.kinds", r#"["volume", "bluetooth", "brightness"]"#).unwrap();
    assert_eq!(restarts(&before, &after), None, "the Bluetooth reader runs for the module");
    assert!(after.osd.kinds.contains(&alpheus_config::notify::osd_kind::OsdKind::Bluetooth), "and the pill reads the kinds at each change");
}

#[test]
fn a_kind_bringing_a_source_restarts() {
    let before = BarConfig::from_text(OSD_ON).unwrap();
    let after = with(&before, "osd.kinds", r#"["volume", "layout"]"#).unwrap();
    assert_eq!(restarts(&before, &after), Some("to start the keyboard reader"));
    let refused = with(&BarConfig::from_text("modules = [\"osd\"]").unwrap(), "osd.kinds", r#"["dnd"]"#);
    assert_eq!(
        refused.unwrap_err(),
        BarConfig::from_text("modules = [\"osd\"]\n[osd]\nkinds = [\"dnd\"]").unwrap_err(),
        "dnd needs notifications"
    );
}

#[test]
fn the_apps_verb_answers_the_history_as_the_wire_reads_it() {
    use crate::features::settings::app::apps_reply;
    let apps: Vec<String> = ["Fictional Chat", "Example Mail"].map(Into::into).into();
    let Reply::Settings(text) = apps_reply(apps.clone()) else { panic!("a body") };
    assert_eq!(alpheus_common::wire::settings::decode_apps(&text), Ok(apps));
    assert_eq!(apps_reply(Vec::new()), Reply::Settings(String::new()), "an empty history, an empty body");
}
