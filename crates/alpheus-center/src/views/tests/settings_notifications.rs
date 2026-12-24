//! The Notifications page as snapshots: its rows with the rules list open, and the rules' picker.

use crate::app::center::App;
use crate::app::center::tabs::settings::AppPicker;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::app::center::tabs::settings::testing::{app, body, set};
use crate::state::item::Item;
use crate::state::overlay::Overlay;
use crate::state::tab::Tab;
use crate::ui::testing::draw;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::wire::settings::origin::Origin;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::Instant;

/// The page over a bar with the three modules it needs, two rules saved, the list open on the first.
fn page() -> App {
    let mut b = body();
    set(&mut b, "modules", Origin::File, r#"["clock", "notifications", "osd", "privacy"]"#, None);
    set(
        &mut b,
        "notifications.rules",
        Origin::Saved,
        r#"[{ action = "mute", app = "Fictional Chat" }, { app = "Example Mail", urgency = "critical" }]"#,
        None,
    );
    set(&mut b, "osd.kinds", Origin::File, r#"["volume", "dnd"]"#, None);
    let mut a = app(b);
    a.go_tab(Tab::Settings, Instant::now());
    a.settings.set_page(Page::Notifications);
    a.focus = a.items().iter().position(|i| *i == Item::Setting(SettingItem::Row("notifications.rules"))).unwrap();
    a.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), Instant::now());
    a.focus += 1;
    a
}

#[test]
fn settings_notifications_page() {
    insta::assert_snapshot!("notifications_page_87x26", draw(&page(), 87, 26).0.join("\n"));
}

#[test]
fn the_rule_picker_lists_the_apps_then_other() {
    let mut a = page();
    a.overlay = Overlay::AppPicker(AppPicker { apps: vec!["Fictional Chat".into(), "Example Mail".into()], at: 1 });
    insta::assert_snapshot!("notifications_picker_87x26", draw(&a, 87, 26).0.join("\n"));
}
