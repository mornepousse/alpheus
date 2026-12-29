//! The Settings tab's screens as snapshots: the Bar page in the rail and in the classic layout, a
//! wide body with the page rail, the text box with a refusal, the restart question, no daemon.

use crate::app::center::App;
use crate::app::center::tabs::settings::TextEdit;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::app::center::tabs::settings::testing::{app, body, set};
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use crate::state::overlay::asked::Asked;
use crate::state::overlay::confirm::Confirm;
use crate::state::tab::Tab;
use crate::ui::testing::draw;
use alpheus_common::backends::daemon::{NOT_RUNNING, OLDER};
use alpheus_common::settings::keys::key;
use alpheus_common::wire::settings::origin::Origin;

/// The Bar page with each kind of origin on show, the cursor on the saved height.
fn bar_app() -> App {
    let mut b = body();
    set(&mut b, "height", Origin::Saved, "30", Some("24"));
    set(&mut b, "font.size", Origin::File, "13.5", None);
    set(&mut b, "clock.calendar", Origin::Saved, "true", None);
    set(&mut b, "clock.date", Origin::Stale, "\"%x\"", None);
    let mut a = app(b);
    a.focus = a.items().iter().position(|i| *i == crate::state::item::Item::Setting(SettingItem::Row("height"))).unwrap();
    a
}

fn shot(name: &str, a: &App, sizes: &[(u16, u16)]) {
    for (w, h) in sizes {
        insta::assert_snapshot!(format!("{name}_{w}x{h}"), draw(a, *w, *h).0.join("\n"));
    }
}

#[test]
fn settings_bar_page_87x26() {
    shot("bar_page", &bar_app(), &[(87, 26)]);
}

#[test]
fn settings_bar_page_classic() {
    shot("bar_page", &bar_app(), &[(80, 24)]);
}

#[test]
fn a_wide_body_has_the_page_rail() {
    let mut a = bar_app();
    a.settings.set_page(alpheus_common::settings::keys::page::Page::Notifications);
    a.focus = 0;
    shot("notifications_wide", &a, &[(120, 36)]);
}

#[test]
fn an_open_list_shows_its_entries() {
    let mut a = bar_app();
    a.settings.open = Some("modules");
    shot("open_list", &a, &[(87, 26)]);
}

#[test]
fn settings_text_box_with_error() {
    let mut a = bar_app();
    a.overlay = Overlay::SettingText(TextEdit {
        key: key("font.family").unwrap(),
        text: "Example Sans".into(),
        error: Some("font.family: a family name is at most 64 characters".into()),
        target: crate::app::center::tabs::settings::EditTarget::Value,
        waiting: false,
    });
    shot("text_box_error", &a, &[(87, 26)]);
}

#[test]
fn the_restart_question_names_why() {
    let mut a = bar_app();
    a.overlay = Overlay::Confirm(Confirm {
        action: Asked::Setting { key: "modules", value: "[]".into(), reason: "to start the Bluetooth reader".into() },
        yes_focused: false,
    });
    shot("restart_question", &a, &[(87, 26)]);
}

#[test]
fn no_daemon_shows_the_not_running_line_only() {
    for (why, name) in [(NOT_RUNNING, "not_running"), (OLDER, "older")] {
        let mut a = bar_app();
        a.settings.load(Err(why.into()));
        let rows = draw(&a, 87, 26).0;
        let body: String = rows.iter().map(|r| r.chars().skip(21).collect::<String>()).collect::<Vec<_>>().join("\n");
        let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains(why), "{name}: {body}");
        assert!(!body.contains("Bar height") && !body.contains("Reset this page"), "{name}: {body}");
        shot(name, &a, &[(87, 26)]);
    }
    let mut a = bar_app();
    a.settings.body = Loadable::Loading;
    a.settings.rebuild();
    assert_eq!(a.tab, Tab::Settings);
    shot("loading", &a, &[(87, 26)]);
}

#[test]
fn settings_launcher_page() {
    let mut b = body();
    set(&mut b, "launcher.rows", Origin::Saved, "12", Some("8"));
    set(&mut b, "launcher.search", Origin::Default, "\"https://s.example/?q={query}\"", None);
    set(&mut b, "launcher.query_history", Origin::Default, "0", None);
    set(&mut b, "launcher.skin_tone", Origin::Saved, "\"medium-dark\"", None);
    set(&mut b, "launcher.wallpaper.dir", Origin::Saved, "\"~/Pictures/Walls\"", None);
    let mut a = app(b);
    a.settings.set_page(alpheus_common::settings::keys::page::Page::Launcher);
    a.focus = 0;
    shot("launcher_page", &a, &[(87, 26)]);
}

/// The file's name after a long value is never cut, and a dim row says so in one short word
/// (the reason is the hint, which has the whole line).
#[test]
fn a_long_value_leaves_its_tag_whole() {
    let mut b = body();
    set(&mut b, "launcher.search", Origin::File, "\"https://search.example.org/results?q={query}&lang=en\"", None);
    let mut a = app(b);
    a.settings.set_page(alpheus_common::settings::keys::page::Page::Launcher);
    a.focus = 0;
    let rows = draw(&a, 87, 26).0;
    let row = rows.iter().find(|r| r.contains("Web search URL")).expect("the row");
    assert!(row.contains("launcher.toml"), "{row}");
}
