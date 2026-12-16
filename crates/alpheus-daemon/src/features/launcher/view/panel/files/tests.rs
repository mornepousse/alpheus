//! The recent files' rows and card, on invented files.

use super::*;
use crate::clock::LocalTime;
use crate::features::launcher::config::LauncherConfig;
use crate::features::launcher::files::rank::tests::file;
use crate::features::launcher::history::History;
use crate::features::launcher::matching::Mode;
use crate::features::launcher::view::tests::{NOW, assert_no_raw_hostile_characters, draw_in, snapshot_with_shapes, tool_text};
use crate::features::launcher::view::{BoxLayout, fit, launcher_layout};
use crate::keys::Key;

fn files_box(files: Vec<RecentFile>) -> (Launcher, BoxLayout) {
    let mut l = Launcher::for_apps(LauncherConfig::default(), vec![], History::empty(200), NOW);
    l.home = Some("/home/user".into());
    l.key(Key::Char('~'));
    assert_eq!(l.mode, Mode::Files);
    l.set_recent(files);
    let b = launcher_layout(232, 49, l.has_modes());
    fit(&mut l, &b);
    (l, b)
}

fn with_facts(mut f: RecentFile, size: u64, mtime: i64) -> RecentFile {
    f.facts = Some(crate::features::launcher::files::FileFacts { size, mtime });
    f
}

#[test]
fn the_parent_line_shows_the_home_as_a_tilde() {
    assert_eq!(parent_line("/home/user/Documents", Some("/home/user")), "~/Documents");
    assert_eq!(parent_line("/home/user", Some("/home/user")), "~");
    assert_eq!(parent_line("/home/username/x", Some("/home/user")), "/home/username/x", "a component boundary");
    assert_eq!(parent_line("/", Some("/home/user")), "/");
    assert_eq!(parent_line("/home/user/Documents", None), "/home/user/Documents");
}

#[test]
fn a_file_row_snapshot() {
    let files = vec![
        file("/home/user/Documents/report.pdf", false),
        file("/home/user/Projects", true),
        file("/home/user/Документы/очень-длинная-папка/заметки.txt", false),
    ];
    let (l, b) = files_box(files);
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    assert!(text.iter().any(|r| r.contains("report.pdf")) && text.iter().any(|r| r.contains("~/Documents")), "{text:#?}");
    insta::assert_snapshot!("file_rows", snapshot_with_shapes(&rows));
}

#[test]
fn a_missing_file_row_snapshot() {
    let mut gone = file("/home/user/Documents/gone.txt", false);
    gone.missing = true;
    let (l, b) = files_box(vec![gone, file("/home/user/there.txt", false)]);
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    assert!(text.iter().any(|r| r.contains("gone.txt") && r.contains("missing")), "{text:#?}");
    insta::assert_snapshot!("file_row_missing", snapshot_with_shapes(&rows));
}

#[test]
fn a_folder_card_snapshot() {
    let mut folder = file("/home/user/Projects", true);
    folder.facts = None;
    let (l, b) = files_box(vec![folder]);
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    let card: Vec<&str> = text.iter().map(|r| r.get(62..).unwrap_or("")).collect();
    assert!(card.iter().any(|r| r.contains("folder")), "the card names the kind: {text:#?}");
    insta::assert_snapshot!("folder_card", snapshot_with_shapes(&rows));
}

#[test]
fn the_card_gives_the_size_and_the_modified_date() {
    let mtime = 1_800_000_000;
    let (l, b) = files_box(vec![with_facts(file("/home/user/Documents/report.pdf", false), 1_536, mtime)]);
    let text = tool_text(&draw_in(&l, &b));
    let t = LocalTime::from_epoch(mtime);
    let date = format!("{:04}-{:02}-{:02} {:02}:{:02}", t.year, t.month, t.day, t.hour, t.minute);
    assert!(text.iter().any(|r| r.contains("1.5 KB")), "{text:#?}");
    assert!(text.iter().any(|r| r.contains(&date)), "{date}: {text:#?}");
    assert_eq!(
        [size_text(0), size_text(1023), size_text(1024), size_text(5 * 1024 * 1024), size_text(3 << 30)],
        ["0 B", "1023 B", "1.0 KB", "5.0 MB", "3.0 GB"]
    );
}

#[test]
fn a_name_with_control_characters_is_drawn_safely() {
    let mut hostile = file("/home/user/a\nb\u{1b}[31mc\u{202e}d.txt", false);
    hostile.href = String::new();
    let (l, b) = files_box(vec![hostile]);
    let rows = draw_in(&l, &b);
    assert_no_raw_hostile_characters(&rows);
    let text = tool_text(&rows).join("\n");
    assert!(!text.contains('\u{1b}'), "{text:?}");
}

/// A directory's `st_size` is a filesystem artefact (4096 B), not something to show.
#[test]
fn a_folders_card_shows_the_date_and_no_size() {
    let mtime = 1_800_000_000;
    let (l, b) = files_box(vec![with_facts(file("/home/user/Projects", true), 4_096, mtime)]);
    let text = tool_text(&draw_in(&l, &b));
    let t = LocalTime::from_epoch(mtime);
    let date = format!("{:04}-{:02}-{:02} {:02}:{:02}", t.year, t.month, t.day, t.hour, t.minute);
    assert!(text.iter().any(|r| r.contains(&date)), "{date}: {text:#?}");
    assert!(!text.iter().any(|r| r.contains("4.0 KB") || r.contains("4096 B")), "{text:#?}");
}

#[test]
fn a_home_with_a_trailing_slash_still_shows_as_a_tilde() {
    assert_eq!(parent_line("/home/user/Documents", Some("/home/user/")), "~/Documents");
    assert_eq!(parent_line("/home/user", Some("/home/user/")), "~");
    assert_eq!(parent_line("/home/user/Documents", Some("//")), "/home/user/Documents", "a home that is only slashes is no home");
}

const LONG_FOLDER: &str = "/home/user/Documents/a-rather-long-folder-name/and-another-one";

/// The folder line is cut to the room the row has, not to a fixed width: a line that fits the pane
/// shows whole, one that does not keeps both of its ends.
#[test]
fn the_folder_line_takes_the_room_there_is() {
    let (l, b) = files_box(vec![file(&format!("{LONG_FOLDER}/report.pdf"), false)]);
    let text = tool_text(&draw_in(&l, &b));
    assert!(text.iter().any(|r| r.contains("~/Documents/a-rather-long-folder-name/and-another-one")), "{text:#?}");
    let narrow = format!("/home/user/{}/{}/end-folder", "d".repeat(120), "e".repeat(120));
    let (l, b) = files_box(vec![file(&format!("{narrow}/report.pdf"), false)]);
    let text = tool_text(&draw_in(&l, &b));
    let list: Vec<&str> = text.iter().map(|r| r.get(..62).unwrap_or(r)).collect();
    assert!(list.iter().any(|r| r.contains("~/ddd") && r.contains('…') && r.contains("eee/end-folder")), "both ends: {list:#?}");
    let card: Vec<&str> = text.iter().map(|r| r.get(62..).unwrap_or("")).collect();
    assert!(card.iter().any(|r| r.contains("~/ddd") && r.contains('…') && r.contains("eee/end-folder")), "the card too: {card:#?}");
}

/// The card lists what Ctrl+K and the keys run: the same labels and keys, three keys for the
/// last copy, one list for a file, a folder and a missing one.
#[test]
fn the_card_equals_the_action_list() {
    use crate::features::launcher::actions::row_actions;
    use crate::features::launcher::matching::Source;
    let mut gone = file("/home/user/gone.txt", false);
    gone.missing = true;
    let (mut l, _) = files_box(vec![file("/home/user/a.txt", false), file("/home/user/Projects", true), gone]);
    l.config.open = vec!["opener".into()];
    l.config.copy = vec!["clip-it".into()];
    for i in 0..3 {
        let list: Vec<(String, String)> =
            row_actions(&l, Source::File(i)).iter().map(|r| (r.label.to_string(), r.keys.join(" "))).collect();
        let card = file_card(&l, i).unwrap();
        let shown: Vec<(String, String)> = card
            .actions
            .iter()
            .map(|a| (a.label.to_string(), a.keys.iter().flatten().map(|k| k.to_string()).collect::<Vec<_>>().join(" ")))
            .collect();
        assert_eq!(shown, list, "file {i}");
        assert!(shown.iter().any(|a| a.1 == "Ctrl Shift C"), "{shown:?}");
    }
    l.config.copy.clear();
    assert!(file_card(&l, 0).unwrap().actions.iter().all(|a| !a.label.contains("Copy")), "no copy command: no copy action");
}

fn footer(l: &mut Launcher) -> String {
    let b = launcher_layout(232, 49, l.has_modes());
    fit(l, &b);
    draw_in(l, &b).rows.last().unwrap().text()
}

#[test]
fn the_footer_names_ctrl_k_on_file_and_symbol_rows_only() {
    let (mut l, _) = files_box(vec![file("/home/user/a.txt", false)]);
    l.config.open = vec!["opener".into()];
    let on_file = footer(&mut l);
    assert!(on_file.contains("Ctrl") && on_file.contains("Actions"), "{on_file:?}");
    // With no opener and no copy tool the list still holds Preview, which needs neither.
    l.config.open.clear();
    l.config.copy.clear();
    assert!(footer(&mut l).contains("Actions"));

    let config = LauncherConfig::from_text("copy = [\"clip-it\"]").unwrap();
    let mut l = Launcher::for_apps(config, vec![], History::empty(200), NOW);
    for c in ":euro sign".chars() {
        l.key(Key::Char(c));
    }
    let on_symbol = footer(&mut l);
    assert!(on_symbol.contains("Ctrl") && on_symbol.contains("Actions"), "{on_symbol:?}");

    let mut l = Launcher::for_apps(LauncherConfig::default(), vec![], History::empty(200), NOW);
    l.key(Key::Char('2'));
    l.key(Key::Char('+'));
    l.key(Key::Char('2'));
    assert!(!footer(&mut l).contains("Actions"), "a calculator row has no list");
}

/// Ctrl+K's list as drawn: one line per action with its keys at the right, the file's card kept.
#[test]
fn the_open_list_snapshot() {
    let (mut l, b) = files_box(vec![file("/home/user/Documents/report.pdf", false)]);
    l.config.open = vec!["opener".into()];
    l.config.copy = vec!["clip-it".into()];
    l.key(Key::CtrlK);
    l.key(Key::Down);
    fit(&mut l, &b);
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    assert!(text.iter().any(|r| r.contains("Open folder") && r.contains("Ctrl ⏎")), "{text:#?}");
    insta::assert_snapshot!("action_list", snapshot_with_shapes(&rows));
}

#[test]
fn the_symbol_card_equals_the_action_list() {
    use crate::features::launcher::actions::row_actions;
    for (extra, n) in [("copy = [\"clip-it\"]\ntype = [\"typer\", \"-\"]", 3), ("copy = [\"clip-it\"]", 2), ("copy = []", 0)] {
        let config = LauncherConfig::from_text(extra).unwrap();
        let mut l = Launcher::for_apps(config, vec![], History::empty(200), NOW);
        for c in ":euro sign".chars() {
            l.key(Key::Char(c));
        }
        let source = l.selected_hit().unwrap().source;
        let list: Vec<(String, String)> = row_actions(&l, source).iter().map(|r| (r.label.to_string(), r.keys.join(" "))).collect();
        assert_eq!(list.len(), n, "{extra}");
        let b = launcher_layout(232, 49, l.has_modes());
        fit(&mut l, &b);
        let card = super::super::launcher::card(&l, source).unwrap();
        let shown: Vec<(String, String)> = card
            .actions
            .iter()
            .map(|a| (a.label.to_string(), a.keys.iter().flatten().map(|k| k.to_string()).collect::<Vec<_>>().join(" ")))
            .collect();
        assert_eq!(shown, list, "{extra}");
    }
}

/// Ctrl+R's sheet: the crumb, the filter in the field, the kept searches, the footer's keys.
#[test]
fn the_recent_searches_sheet_is_drawn() {
    let (mut l, b) = files_box(vec![]);
    l.queries_path = Some("/nowhere/launcher-queries".into());
    l.key(Key::CtrlR);
    l.open_recall(vec!["firefox".into(), "report".into(), "invoice".into()]);
    fit(&mut l, &b);
    let text = tool_text(&draw_in(&l, &b)).join("\n");
    for want in ["Recent searches", "firefox", "report", "invoice", "Use", "Forget", "Back"] {
        assert!(text.contains(want), "{want} in {text}");
    }
    for c in "rep".chars() {
        l.key(Key::Char(c));
    }
    let text = tool_text(&draw_in(&l, &b)).join("\n");
    assert!(text.contains("report") && !text.contains("firefox") && !text.contains("invoice"), "{text}");
    l.key(Key::Escape);
    let text = tool_text(&draw_in(&l, &b)).join("\n");
    assert!(!text.contains("Recent searches"), "{text}");
}
