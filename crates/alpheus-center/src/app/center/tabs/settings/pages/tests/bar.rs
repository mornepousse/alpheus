//! The Bar page: its lists and its screen, over `FakeSettings`.

use crate::app::center::App;
use crate::app::center::tabs::settings::lists::{self, FEATURES};
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::app::center::tabs::settings::testing::{app, body, set};
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::state::item::Item;
use crate::state::overlay::Overlay;
use crate::ui::testing::draw;
use alpheus_common::settings::keys::key;
use alpheus_common::wire::settings::origin::Origin;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::Instant;

const MODULES: &str = r#"["workspaces", "osd", "clock", "volume", "displays"]"#;

/// The Bar page with the modules list open, the cursor on `focus`.
fn page(raw: &str, focus: SettingItem) -> App {
    let mut b = body();
    set(&mut b, "modules", Origin::Saved, raw, Some(r#"["launcher", "workspaces", "clock"]"#));
    let mut a = app(b);
    a.settings.open = Some("modules");
    a.focus = a.items().iter().position(|i| *i == Item::Setting(focus.clone())).unwrap_or_else(|| panic!("{focus:?} is not on the page"));
    a
}

fn press(a: &mut App, code: KeyCode, mods: KeyModifiers) {
    a.on_key(KeyEvent::new(code, mods), Instant::now());
}

/// The sets and checks the app queued, as `set key value`: a class S key (the modules) is checked first.
fn sent(a: &mut App) -> Vec<String> {
    a.take_requests()
        .into_iter()
        .filter_map(|r| match r {
            Request::Do(Op::Settings(SettingsOp::Set { key, value })) => Some(format!("set {key} {value}")),
            Request::Do(Op::Settings(SettingsOp::Check { key, value })) => Some(format!("check {key} {value}")),
            _ => None,
        })
        .collect()
}

#[test]
fn modules_list_has_cells_then_features_without_a_cell() {
    let k = key("modules").unwrap();
    let e = lists::entries(k, MODULES);
    let words: Vec<(&str, bool, bool)> = e.iter().map(|e| (e.text.as_str(), e.on, e.divider)).collect();
    // The cells that are on, in the bar's order, then the others in the table's.
    assert_eq!(&words[..3], [("workspaces", true, false), ("clock", true, false), ("volume", true, false)]);
    let line = words.iter().position(|w| w.2).expect("the dim line");
    assert_eq!(words[line].0, "features without a cell");
    assert!(words[..line].iter().all(|w| !FEATURES.contains(&w.0)), "no feature among the cells");
    // After the line, the features: the ones that are on first, in their order, then the others.
    assert_eq!(&words[line + 1..], [("osd", true, false), ("displays", true, false), ("quick", false, false)]);
    assert_eq!(e.len(), alpheus_common::settings::keys::MODULES.len() + 1, "every module once, and the line");
}

#[test]
fn a_feature_without_a_cell_is_not_movable_and_a_cell_never_passes_into_them() {
    let mut a = page(MODULES, SettingItem::Entry("modules", 0));
    let entries = lists::entries(key("modules").unwrap(), MODULES);
    let at = |text: &str| entries.iter().position(|e| e.text == text).unwrap();
    for (word, up) in [("osd", true), ("osd", false), ("displays", false)] {
        a.focus = a.items().iter().position(|i| *i == Item::Setting(SettingItem::Entry("modules", at(word)))).unwrap();
        press(&mut a, if up { KeyCode::Up } else { KeyCode::Down }, KeyModifiers::SHIFT);
        assert!(sent(&mut a).is_empty(), "{word} has no place to move to");
    }
    // The last cell that is on goes no further down: the next entry is an off cell, then the line.
    a.focus = a.items().iter().position(|i| *i == Item::Setting(SettingItem::Entry("modules", at("volume")))).unwrap();
    press(&mut a, KeyCode::Down, KeyModifiers::SHIFT);
    assert!(sent(&mut a).is_empty());
    // A cell moves, and the features keep their words in the saved list.
    a.focus = a.items().iter().position(|i| *i == Item::Setting(SettingItem::Entry("modules", at("workspaces")))).unwrap();
    press(&mut a, KeyCode::Down, KeyModifiers::SHIFT);
    assert_eq!(sent(&mut a), [r#"check modules ["clock", "workspaces", "volume", "osd", "displays"]"#]);
    // Enter on the line does nothing.
    a.focus = a.items().iter().position(|i| *i == Item::Setting(SettingItem::Entry("modules", at("features without a cell")))).unwrap();
    press(&mut a, KeyCode::Enter, KeyModifiers::NONE);
    assert!(a.take_requests().is_empty() && matches!(a.overlay, Overlay::None));
}

#[test]
fn a_feature_toggles_like_a_module() {
    let mut a = page(MODULES, SettingItem::Entry("modules", 0));
    let entries = lists::entries(key("modules").unwrap(), MODULES);
    let quick = entries.iter().position(|e| e.text == "quick").unwrap();
    a.focus = a.items().iter().position(|i| *i == Item::Setting(SettingItem::Entry("modules", quick))).unwrap();
    press(&mut a, KeyCode::Enter, KeyModifiers::NONE);
    let queued = a.take_requests();
    assert!(
        queued.iter().any(|r| format!("{r:?}").contains(r#"[\"workspaces\", \"osd\", \"clock\", \"volume\", \"displays\", \"quick\"]"#)),
        "{queued:?}"
    );
}

#[test]
fn disks_measured_caps_at_four() {
    let four = r#"["/fictional/a", "/fictional/b", "/fictional/c", "/fictional/d"]"#;
    let mut b = body();
    set(&mut b, "resources.disk_mounts", Origin::Default, four, None);
    let mut a = app(b);
    a.settings.open = Some("resources.disk_mounts");
    a.focus = a.items().iter().position(|i| *i == Item::Setting(SettingItem::Add("resources.disk_mounts"))).unwrap();
    press(&mut a, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(a.overlay, Overlay::None), "a fifth mount opens no box");
    let mut b = body();
    set(&mut b, "resources.disk_mounts", Origin::Default, r#"["/fictional/a"]"#, None);
    let mut a = app(b);
    a.settings.open = Some("resources.disk_mounts");
    a.focus = a.items().iter().position(|i| *i == Item::Setting(SettingItem::Add("resources.disk_mounts"))).unwrap();
    press(&mut a, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(a.overlay, Overlay::SettingText(_)), "one under the cap opens the box");
}

#[test]
fn fallback_fonts_is_an_ordered_list() {
    let k = key("font.fallback").unwrap();
    assert!(matches!(k.widget, alpheus_common::settings::keys::widget::Widget::Strings { ordered: true, max_items: 8, .. }));
    let mut b = body();
    set(&mut b, "font.fallback", Origin::Default, r#"["Example Sans", "Example Symbols"]"#, None);
    let mut a = app(b);
    a.settings.open = Some("font.fallback");
    a.focus = a.items().iter().position(|i| *i == Item::Setting(SettingItem::Entry("font.fallback", 0))).unwrap();
    press(&mut a, KeyCode::Down, KeyModifiers::SHIFT);
    assert_eq!(sent(&mut a), [r#"set font.fallback ["Example Symbols", "Example Sans"]"#], "the whole list, once");
}

#[test]
fn settings_bar_page_full() {
    let mut b = body();
    set(&mut b, "modules", Origin::Saved, MODULES, Some(r#"["launcher", "workspaces", "clock"]"#));
    set(&mut b, "height", Origin::Saved, "30", Some("24"));
    set(&mut b, "font.family", Origin::File, "\"Example Mono\"", None);
    set(&mut b, "font.fallback", Origin::Default, r#"["Example Sans"]"#, None);
    set(&mut b, "clock.format", Origin::Saved, "\"%H:%M:%S\"", None);
    set(&mut b, "resources.show", Origin::Default, r#"["cpu", "memory"]"#, None);
    set(&mut b, "resources.disk_mounts", Origin::Default, r#"["/fictional/data"]"#, None);
    let mut a = app(b);
    a.settings.open = Some("modules");
    a.focus = a.items().iter().position(|i| *i == Item::Setting(SettingItem::Entry("modules", 1))).unwrap();
    insta::assert_snapshot!("settings_bar_page_full", draw(&a, 100, 44).0.join("\n"));
}
