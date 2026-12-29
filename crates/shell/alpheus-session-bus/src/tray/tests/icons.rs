use crate::tray::icons::*;
use crate::tray::items::Item;
use crate::tray::prop::Prop;
use crate::tray::tests::testing::{Answers, Fake, items};
use alpheus_base::width::text_width;
use alpheus_sources::session::tray::glyphs::{BLUETOOTH, DISCORD, KDE_CONNECT, NETWORK, SPOTIFY, STEAM, TELEGRAM};
use alpheus_sources::session::tray::icon::Icon;
#[cfg(test)]
use alpheus_sources::session::tray::status::Status;
use alpheus_sources::session::tray::tray_icon::TrayIcon;
use std::collections::BTreeMap;

fn no_overrides() -> BTreeMap<String, String> {
    BTreeMap::new()
}

fn one(fake: Fake) -> Item {
    items(&[fake]).remove(0)
}

fn glyph(c: char) -> Icon {
    Icon::Glyph(c.to_string())
}

#[test]
fn glyph_by_id_then_icon_name_then_tooltip_then_process() {
    let all = Fake::new(&[(Prop::Id, "steam"), (Prop::IconName, "discord"), (Prop::ToolTip, "Telegram")]).process("spotify");
    assert_eq!(icon(&one(all), &no_overrides()), glyph(STEAM), "the Id first");
    let no_id = Fake::new(&[(Prop::Id, "nimbus"), (Prop::IconName, "discord"), (Prop::ToolTip, "Telegram")]).process("spotify");
    assert_eq!(icon(&one(no_id), &no_overrides()), glyph(DISCORD), "then the IconName");
    let tooltip = Fake::new(&[(Prop::Id, "nimbus"), (Prop::ToolTip, "Telegram Desktop")]).process("spotify");
    assert_eq!(icon(&one(tooltip), &no_overrides()), glyph(TELEGRAM), "then the tooltip title");
    let process = Fake::new(&[(Prop::Id, "nimbus")]).process("spotify");
    assert_eq!(icon(&one(process), &no_overrides()), glyph(SPOTIFY), "then the process name");
    let title_only = Fake::new(&[(Prop::Title, "Steam")]);
    assert_eq!(icon(&one(title_only), &no_overrides()), Icon::Letter('S'), "Title is not a key of the table");
}

#[test]
fn electron_items_found_by_process_name() {
    let discord =
        Fake::new(&[(Prop::Id, "chrome_status_icon_1"), (Prop::Title, ""), (Prop::Menu, "/org/chromium/DbusMenu")]).process("Discord");
    assert_eq!(icon(&one(discord), &no_overrides()), glyph(DISCORD));
}

#[test]
fn case_insensitive_substring_with_suffixes() {
    assert_eq!(icon(&one(Fake::new(&[(Prop::IconName, "blueman-active")])), &no_overrides()), glyph(BLUETOOTH));
    assert_eq!(icon(&one(Fake::new(&[(Prop::Id, "steam_tray_123")])), &no_overrides()), glyph(STEAM));
    assert_eq!(icon(&one(Fake::new(&[(Prop::Id, "KDEConnect")])), &no_overrides()), glyph(KDE_CONNECT));
    assert_eq!(icon(&one(Fake::new(&[(Prop::IconName, "nm-applet")])), &no_overrides()), glyph(NETWORK));
}

#[test]
fn overrides_win_over_the_table() {
    let overrides = BTreeMap::from([("discord".to_string(), "D".to_string()), ("kettle".to_string(), "\u{f030b}".to_string())]);
    assert_eq!(icon(&one(Fake::new(&[(Prop::Id, "discord")])), &overrides), Icon::Glyph("D".into()));
    let kettle = Fake::new(&[(Prop::Id, "telegram")]).process("kettle");
    assert_eq!(
        icon(&one(kettle), &overrides),
        Icon::Glyph("\u{f030b}".into()),
        "an override on the process name beats the table on the Id"
    );
    let wide = BTreeMap::from([("lumen".to_string(), "日".to_string())]);
    assert_eq!(icon(&one(Fake::new(&[(Prop::Id, "lumen-tray")])), &wide), Icon::Glyph("日".into()), "two cells");
    assert_eq!(icon(&one(Fake::new(&[(Prop::Id, "steam")])), &overrides), glyph(STEAM), "no override: the table");
}

#[test]
fn unknown_app_gets_its_first_letter() {
    assert_eq!(icon(&one(Fake::new(&[(Prop::Title, "nimbus Sync"), (Prop::Id, "quill")])), &no_overrides()), Icon::Letter('N'));
    assert_eq!(letter(&one(Fake::new(&[(Prop::Title, "  · lumen"), (Prop::Id, "quill")]))), 'L', "first alphanumeric");
    assert_eq!(letter(&one(Fake::new(&[(Prop::Title, ""), (Prop::Id, "quill")]))), 'Q', "empty Title, no process: the Id");
    assert_eq!(letter(&one(Fake::new(&[(Prop::Title, "··"), (Prop::Id, "ferry")]))), 'F', "nothing usable in the Title");
    assert_eq!(letter(&one(Fake::new(&[(Prop::Title, "élan")]))), 'É');
    let electron = Fake::new(&[(Prop::Id, "chrome_status_icon_1"), (Prop::Title, "")]).process("nimbus");
    assert_eq!(icon(&one(electron), &no_overrides()), Icon::Letter('N'), "Electron: the process name before the meaningless Id");
    // U+0941 (a Devanagari vowel sign) is alphanumeric but takes no cell.
    assert_eq!(letter(&one(Fake::new(&[(Prop::Title, "\u{941}lumen")]))), 'L', "a letter takes a cell");
    assert_eq!(letter(&one(Fake::new(&[(Prop::Title, "微信"), (Prop::Id, "quill")]))), 'Q', "a letter takes one cell, never two");
    assert_eq!(letter(&one(Fake::new(&[(Prop::Status, "Active")]))), UNKNOWN_LETTER, "nothing known (question 6)");
}

#[test]
fn letter_of_a_silent_item_comes_from_its_process() {
    let silent = Fake::new(&[(Prop::Title, "Nimbus")]).process("kettle").answers(Answers::Timeout);
    let item = one(silent);
    assert!(item.is_ready(), "every Get timed out: shown");
    assert_eq!(icon(&item, &no_overrides()), Icon::Letter('K'));
}

#[test]
fn only_ready_items_are_drawn_in_registration_order() {
    let list = items(&[
        Fake::new(&[(Prop::Id, "steam"), (Prop::Status, "Passive")]),
        Fake::new(&[(Prop::Id, "nimbus")]).answers(Answers::Never),
        Fake::new(&[(Prop::Title, "Kettle"), (Prop::Status, "NeedsAttention")]),
    ]);
    assert_eq!(list.len(), 3);
    let drawn = icons(&list, &no_overrides());
    assert_eq!(
        drawn,
        vec![
            TrayIcon { key: list[0].key.clone(), icon: glyph(STEAM), status: Status::Passive },
            TrayIcon { key: list[2].key.clone(), icon: Icon::Letter('K'), status: Status::NeedsAttention },
        ]
    );
}

#[test]
fn every_table_glyph_is_one_cell() {
    for (needle, c) in TABLE {
        assert_eq!(text_width(&c.to_string()), 1, "{needle}");
        assert_eq!(*needle, needle.to_lowercase(), "needles are lower-case");
    }
    assert_eq!(text_width(&UNKNOWN_LETTER.to_string()), 1);
}

#[test]
fn the_test_proc_root_is_removed_even_after_a_panic() {
    use super::testing::Proc;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let root = std::env::temp_dir().join(format!("alpheus-{}-tray-proc-guard-test", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let result = catch_unwind(AssertUnwindSafe(|| {
        let _proc = Proc(root.clone());
        panic!("a test above host() panicking, e.g. an unwrap() or a failed assertion");
    }));
    assert!(result.is_err(), "the panic must still have happened");
    assert!(!root.exists(), "the guard must remove the proc root even so");
}

#[test]
fn the_longest_matching_override_wins() {
    // "steam" is the alphabetically first key of the two, but
    // "steamwebhelper" is the more specific (longer) match for this Id —
    // the longer needle must win, not whichever a BTreeMap iterates first.
    let overrides = BTreeMap::from([("steam".to_string(), "A".to_string()), ("steamwebhelper".to_string(), "B".to_string())]);
    let item = one(Fake::new(&[(Prop::Id, "steamwebhelper")]));
    assert_eq!(icon(&item, &overrides), Icon::Glyph("B".into()));
    let plain_steam = one(Fake::new(&[(Prop::Id, "steam")]));
    assert_eq!(icon(&plain_steam, &overrides), Icon::Glyph("A".into()), "only the shorter needle matches here");
}

/// U+0130 (capital dotted I) lower-cases, with `str::to_lowercase`, to two
/// code points (U+0069 U+0307): the config loader lower-cases
/// `[tray.icons]` keys the same way (T7 review), so the matcher must
/// lower-case the item's fields with that same `str::to_lowercase` —
/// never a one-char-to-one-char fold — or an override key whose
/// lower-casing expands would never match.
#[test]
fn case_folding_that_expands_the_haystack_still_matches() {
    let key = "İstanbul".to_lowercase();
    let overrides = BTreeMap::from([(key, "\u{f0317}".to_string())]);
    let item = one(Fake::new(&[(Prop::Id, "İstanbul Tray")]));
    assert_eq!(icon(&item, &overrides), Icon::Glyph("\u{f0317}".into()), "the expanded fold still matches as a substring");
}
