//! What a whole `bar.toml` gives for `media_config.rs`.

use super::support::file;
use crate::bar::bar_config::BarConfig;
use crate::bar::module_id::ModuleId;
use crate::modules::media_config::{MediaConfig, TITLE_MAX_MAX, TITLE_MAX_MIN};

#[test]
fn media_defaults_and_settings() {
    let d = BarConfig::default();
    assert_eq!(d.media, MediaConfig { title_max: 30, ignore: vec!["kdeconnect".to_string()] });
    assert!(d.modules.contains(&ModuleId::Media), "on by default");
    assert_eq!(BarConfig::from_text("height = 22").unwrap().media, MediaConfig::default(), "absent: defaults");
    let c = BarConfig::from_text("[media]\ntitle_max = 50\nignore = [\"firefox\", \"chromium\"]\n").unwrap();
    assert_eq!((c.media.title_max, c.media.ignore), (50, vec!["firefox".to_string(), "chromium".to_string()]));
    let c = BarConfig::from_text("[media]\nignore = []\n").unwrap();
    assert_eq!((c.media.title_max, c.media.ignore), (30, Vec::<String>::new()), "[] ignores only playerctld; title_max kept");
    for bound in [TITLE_MAX_MIN, TITLE_MAX_MAX] {
        let c = BarConfig::from_text(&format!("[media]\ntitle_max = {bound}\n")).unwrap();
        assert_eq!(c.media.title_max, bound, "bounds included");
    }
}

#[test]
fn media_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[media]\ntitle_max = 7").contains("media.title_max 7 out of range 8 to 80"), "{}", err("[media]\ntitle_max = 7"));
    assert!(err("[media]\ntitle_max = 81").contains("media.title_max 81"));
    assert!(BarConfig::from_text("[media]\ntitle_max = -1").is_err(), "not a u16");
    assert!(BarConfig::from_text("[media]\ntitle_max = 70000").is_err(), "not a u16");
    assert!(BarConfig::from_text("[media]\nignore = \"kdeconnect\"").is_err(), "a list, not a string");
    assert!(err("[media]\nscroll = true").contains("scroll"), "unknown key refused");
    let (c, w) = BarConfig::load(&file("media", "[media]\ntitle_max = 5\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid") && w.contains("media.title_max")));
}
