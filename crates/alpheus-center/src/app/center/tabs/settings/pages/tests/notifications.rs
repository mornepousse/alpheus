use super::super::super::testing::{body, set};
use crate::app::center::tabs::settings::pages::notifications::entry_dim;
use crate::app::center::tabs::settings::pages::notifications::rows;
use crate::app::center::tabs::settings::rows::list_of;
use alpheus_common::wire::settings::SettingsBody;
use alpheus_common::wire::settings::origin::Origin;

fn paths(body: &SettingsBody) -> Vec<&'static str> {
    rows(body).iter().map(|r| r.key.path).collect()
}

#[test]
fn osd_rows_follow_the_notification_rows() {
    assert_eq!(
        paths(&body()),
        [
            "notifications.timeout",
            "notifications.timeout_min",
            "notifications.timeout_max",
            "notifications.max_visible",
            "notifications.width",
            "notifications.history",
            "notifications.dnd_while_sharing",
            "notifications.rules",
            "failed.notify",
            "osd.kinds",
            "osd.timeout_ms"
        ],
        "the bubbles, then the pills: which, then for how long"
    );
}

#[test]
fn dnd_kind_is_dim_without_notifications_in_modules() {
    let with = |modules: &str| {
        let mut b = body();
        set(&mut b, "modules", Origin::File, modules, None);
        b
    };
    let b = with(r#"["clock", "osd"]"#);
    let modules = list_of(&b.rows.iter().find(|r| r.key.path == "modules").unwrap().value);
    let why = entry_dim(modules, "osd.kinds", "dnd").expect("dim");
    assert!(why.contains("notifications") && why.contains("modules"), "the reason says what to do: {why}");
    let on = list_of(r#"["clock", "osd", "notifications"]"#);
    assert_eq!(entry_dim(on.clone(), "osd.kinds", "dnd"), None);
    assert_eq!(entry_dim(Vec::new(), "osd.kinds", "volume"), None, "only dnd needs the server");
    assert_eq!(entry_dim(on, "font.fallback", "dnd"), None, "only the kinds");
}

#[test]
fn a_row_whose_module_is_off_is_dim_with_the_reason() {
    let mut b = body();
    set(&mut b, "modules", Origin::File, r#"["clock"]"#, None);
    let rows = rows(&b);
    let why = |p: &str| rows.iter().find(|r| r.key.path == p).unwrap().dim;
    assert_eq!(why("notifications.timeout"), Some("needs \"notifications\" in modules"));
    assert_eq!(why("osd.timeout_ms"), Some("needs \"osd\" in modules"));
    assert_eq!(why("osd.kinds"), Some("needs \"osd\" in modules"));
    set(&mut b, "modules", Origin::File, r#"["clock", "notifications", "osd"]"#, None);
    let rows = crate::app::center::tabs::settings::pages::notifications::rows(&b);
    assert_eq!(rows.iter().find(|r| r.key.path == "notifications.timeout").unwrap().dim, None);
    assert_eq!(
        rows.iter().find(|r| r.key.path == "notifications.dnd_while_sharing").unwrap().dim,
        Some("needs \"privacy\" in modules"),
        "sharing follows the privacy module"
    );
    assert_eq!(
        rows.iter().find(|r| r.key.path == "failed.notify").unwrap().dim,
        Some("needs \"failed\" in modules"),
        "the failed-units notice follows its module"
    );
    set(&mut b, "modules", Origin::File, r#"["clock", "failed"]"#, None);
    assert_eq!(
        crate::app::center::tabs::settings::pages::notifications::rows(&b).iter().find(|r| r.key.path == "failed.notify").unwrap().dim,
        Some("needs \"notifications\" in modules"),
        "and the notification server it posts to"
    );
}
