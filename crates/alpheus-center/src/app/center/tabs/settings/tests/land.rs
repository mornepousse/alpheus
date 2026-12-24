//! The palette lists every setting by its label and lands on its row.

use super::super::testing::{app, body};
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::state::intent::command::{Command, palette_entries};
use crate::state::item::Item;
use crate::state::overlay::Overlay;
use crate::state::overlay::palette::Palette;
use crate::state::tab::Tab;
use alpheus_common::backends::power::session_commands::SessionCommands;
use alpheus_common::settings::keys::KEYS;
use alpheus_common::settings::keys::page::Page;
use std::time::Instant;

#[test]
fn the_palette_lists_every_setting_by_its_label() {
    let p = palette_entries(&[], &[], &SessionCommands::default());
    for k in KEYS {
        assert!(p.contains(&(k.label.to_string(), Command::Setting(k.path))), "{} missing", k.path);
    }
}

#[test]
fn a_setting_chosen_in_the_palette_lands_on_its_row_on_its_page() {
    let mut a = app(body());
    a.go_tab(Tab::Home, Instant::now());
    a.overlay = Overlay::Palette(Palette { query: "Pill time".into(), selected: 0 });
    let first = a.palette_matches().remove(0);
    assert_eq!(first.1, Command::Setting("osd.timeout_ms"));
    a.palette_run(None, Instant::now());
    assert_eq!(a.tab, Tab::Settings);
    assert_eq!(a.settings.page, Page::Notifications);
    assert_eq!(a.focused(), Some(Item::Setting(SettingItem::Row("osd.timeout_ms"))));
}

#[test]
fn an_appearance_key_lands_on_the_appearance_tab() {
    let mut a = app(body());
    let k = KEYS.iter().find(|k| k.page == Page::Appearance).expect("an appearance key");
    a.run_command(Command::Setting(k.path), Instant::now());
    assert_eq!(a.tab, Tab::Appearance);
}
