//! The recent files' rows and card, on invented files.

use crate::matching::mode::Mode;
use crate::testing::file;
use crate::view::box_layout::{BoxLayout, launcher_layout};
use crate::view::panel::Launcher;
use crate::view::panel::files::*;
use crate::view::panel::fit;
use crate::view::tests::panel::draw_in;
use crate::view::tests::render::{NOW, assert_no_raw_hostile_characters, snapshot_with_shapes, tool_text};
use alpheus_base::sys::clock::LocalTime;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_launcher_kit::files::recent_file::RecentFile;
use alpheus_launcher_kit::usage::history::History;
use alpheus_surface::keys::key::Key;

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
    f.facts = Some(alpheus_launcher_kit::files::file_facts::FileFacts { size, mtime });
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
    use crate::files::action_row::row_actions;
    use crate::matching::source::Source;
    let mut gone = file("/home/user/gone.txt", false);
    gone.missing = true;
    let (mut l, _) = files_box(vec![file("/home/user/a.txt", false), file("/home/user/Projects", true), gone]);
    l.config.open = Some(alpheus_common::exec::argv::Argv::fixed(&["opener"]));
    l.config.copy = Some(alpheus_common::exec::argv::Argv::fixed(&["clip-it"]));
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
    l.config.copy = None;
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
    l.config.open = Some(alpheus_common::exec::argv::Argv::fixed(&["opener"]));
    let on_file = footer(&mut l);
    assert!(on_file.contains("Ctrl") && on_file.contains("Actions"), "{on_file:?}");
    // With no opener and no copy tool the list still holds Preview, which needs neither.
    l.config.open = None;
    l.config.copy = None;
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
    l.config.open = Some(alpheus_common::exec::argv::Argv::fixed(&["opener"]));
    l.config.copy = Some(alpheus_common::exec::argv::Argv::fixed(&["clip-it"]));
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
    use crate::files::action_row::row_actions;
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

use crate::files::preview::{preview_content::PreviewContent, thumb::Thumb};

/// A box on the first file with its preview on and `content` loaded for it.
fn previewing(content: PreviewContent) -> (Launcher, BoxLayout) {
    let (mut l, b) = files_box(vec![with_facts(file("/home/user/Documents/report.txt", false), 2048, 1_700_000_000)]);
    l.key(Key::CtrlSpace);
    assert!(l.preview.as_ref().is_some_and(|p| p.on));
    l.set_preview("/home/user/Documents/report.txt".into(), content);
    (l, b)
}

fn thumb() -> PreviewContent {
    PreviewContent::Thumb(Thumb { width: 2, height: 2, rgba: [255, 0, 0, 255].repeat(4) })
}

#[test]
fn a_text_preview_snapshot() {
    let (l, b) = previewing(PreviewContent::Text("first line\nsecond\tline\n\u{202e}hostile \u{1b}[31m end".into()));
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    assert!(text.iter().any(|r| r.contains("first line")) && text.iter().any(|r| r.contains("second line")), "{text:#?}");
    assert_no_raw_hostile_characters(&rows);
    assert!(
        text.iter().any(|r| r.contains("Esc  Back")) && !text.iter().any(|r| r.contains("Esc  Close")),
        "Esc closes the preview first: {text:#?}"
    );
    insta::assert_snapshot!("text_preview", snapshot_with_shapes(&rows));
}

#[test]
fn the_footer_says_close_again_once_the_preview_is_off() {
    let (mut l, b) = previewing(thumb());
    l.key(Key::Escape);
    assert!(l.preview.is_none());
    let text = tool_text(&draw_in(&l, &b));
    assert!(text.iter().any(|r| r.contains("Esc  Close")) && !text.iter().any(|r| r.contains("Esc  Back")), "{text:#?}");
}

#[test]
fn a_nothing_preview_says_so_with_the_facts() {
    let (l, b) = previewing(PreviewContent::Nothing);
    let text = tool_text(&draw_in(&l, &b));
    assert!(text.iter().any(|r| r.contains("no preview")) && text.iter().any(|r| r.contains("2.0 KB")), "{text:#?}");
}

#[test]
fn a_folder_row_keeps_its_card_and_actions_while_quick_look_is_on() {
    let (mut l, b) = files_box(vec![
        with_facts(file("/home/user/Documents/report.txt", false), 2048, 1_700_000_000),
        with_facts(file("/home/user/Projects", true), 4096, 1_700_000_000),
    ]);
    l.key(Key::CtrlSpace);
    l.set_preview("/home/user/Documents/report.txt".into(), PreviewContent::Text("x".into()));
    l.key(Key::Down);
    assert!(l.preview.as_ref().is_some_and(|p| p.on), "Quick Look stays on");
    assert_eq!(l.preview_wants(), None, "a folder is never loaded");
    let text = tool_text(&draw_in(&l, &b));
    assert!(text.iter().any(|r| r.contains("Open folder")), "{text:#?}");
    assert!(!text.iter().any(|r| r.contains("no preview")), "{text:#?}");
}

#[test]
fn a_thumbnail_preview_snapshot() {
    let (l, b) = previewing(thumb());
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    assert!(text.iter().any(|r| r.contains("report.txt")), "the title stays");
    assert!(!text.iter().any(|r| r.contains("no preview") || r.contains("Open folder")), "the pane is left blank: {text:#?}");
    insta::assert_snapshot!("thumbnail_preview", snapshot_with_shapes(&rows));
}

/// Where the card's shape is painted, in pixels, for 8 px columns, 16 px rows and a 10 px origin:
/// what the painter does with a `Shape` (`row_y`: the slot's top, moved by the nudge in eighths).
fn card_pixels(rows: &alpheus_bar::widgets::boxed::Boxed) -> (u32, u32, u32, u32) {
    let sh = rows.shapes.iter().find(|s| s.kind == alpheus_bar::widgets::boxed::ShapeKind::Card).expect("a card");
    let y = |slot: usize, nudge: i16| {
        (10 + slot as i64 * 16 + (i64::from(nudge) * 16).div_euclid(i64::from(alpheus_bar::widgets::list::EIGHTHS))) as u32
    };
    (
        10 + u32::from(sh.col) * 8,
        y(sh.row, sh.nudge.0),
        10 + (u32::from(sh.col) + u32::from(sh.width)) * 8,
        y(sh.row + usize::from(sh.rows), sh.nudge.1),
    )
}

#[test]
fn the_thumbnail_lands_in_the_card_as_it_is_painted() {
    let (l, b) = previewing(thumb());
    let rows = draw_in(&l, &b);
    let area = preview_area(&l, &b, (10, 10), 16, |c| c as u32 * 8).expect("room for a pane");
    let (cx0, cy0, cx1, cy1) = card_pixels(&rows);
    // Equal margins left and right, the image under the card's top and a blank row above its foot.
    assert_eq!(area.0 - cx0, cx1 - (area.0 + area.2), "margins: card {:?}, image {area:?}", (cx0, cx1));
    assert!(area.1 > cy0 + 16 && area.1 + area.3 + 16 <= cy1, "card {:?}, image {area:?}", (cy0, cy1));
    // The cells under it are blank text (the image is blitted over them), on the rows as painted.
    let text = tool_text(&rows);
    for y in (area.1 - 10) / 16..(area.1 + area.3 - 10) / 16 {
        let line = &text[y as usize];
        let (c0, c1) = ((area.0 - 10) / 8, (area.0 + area.2 - 10) / 8);
        assert!(line.chars().skip(c0 as usize).take((c1 - c0) as usize).all(|c| c == ' '), "slot {y}: {line:?}");
    }
    // A buffer laid out as the painter does it: the blit's centre is the thumbnail's colour, the
    // pane's edge outside is not.
    let (w, h) = (u32::from(b.columns) * 8 + 20, u32::from(b.rows) * 16 + 20);
    let mut px = vec![0x11u8; (w * h * 4) as usize];
    let Some(PreviewContent::Thumb(t)) = l.preview() else { panic!("thumb") };
    alpheus_paint::pixels::blit_scaled(&mut px, w, h, area, (t.width, t.height, &t.rgba));
    let (cx, cy) = (area.0 + area.2 / 2, area.1 + area.3 / 2);
    assert_eq!(alpheus_paint::pixels::pixel(&px, w, cx, cy), Some(alpheus_common::theme::rgb::Rgb(255, 0, 0)));
    assert_eq!(alpheus_paint::pixels::pixel(&px, w, area.0 + area.2 + 1, cy).map(|c| c.0), Some(0x11));
}

#[test]
fn only_a_thumbnail_has_cells() {
    let (l, b) = previewing(PreviewContent::Nothing);
    assert_eq!(preview_cells(&l, &b), None);
    let (l, _) = previewing(thumb());
    assert_eq!(preview_cells(&l, &launcher_layout(60, 20, false)), None, "no card on a narrow box");
}
