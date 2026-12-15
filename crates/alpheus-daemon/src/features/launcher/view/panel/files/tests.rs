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
fn the_parent_line_cuts_by_characters() {
    let long = "/home/user/Документы/очень-длинная-папка";
    let cut = parent_line(long, None, 16);
    assert_eq!(cut.chars().count(), 16);
    assert_eq!(cut.matches('…').count(), 1);
    assert!(cut.starts_with("/home/") && cut.ends_with("папка"), "{cut}");
    assert_eq!(parent_line(long, None, 200), long, "short enough: untouched");
    assert_eq!(parent_line("/home/user/Documents", Some("/home/user"), 200), "~/Documents");
    assert_eq!(parent_line("/home/user", Some("/home/user"), 200), "~");
    assert_eq!(parent_line("/home/username/x", Some("/home/user"), 200), "/home/username/x", "a component boundary");
    assert_eq!(parent_line("/", Some("/home/user"), 20), "/");
    let home_cut = parent_line("/home/user/Документы/очень-длинная-папка", Some("/home/user"), 8);
    assert!(home_cut.starts_with("~/") && home_cut.chars().count() == 8, "{home_cut}");
    assert_eq!(parent_line("/a", None, 0).chars().count(), 1, "never a panic on a zero width");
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
    assert_eq!(parent_line("/home/user/Documents", Some("/home/user/"), 200), "~/Documents");
    assert_eq!(parent_line("/home/user", Some("/home/user/"), 200), "~");
    assert_eq!(parent_line("/home/user/Documents", Some("//"), 200), "/home/user/Documents", "a home that is only slashes is no home");
}
