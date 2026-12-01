//! The launcher's modes drawn as the command panel, on anonymised fixtures.

use super::*;
use crate::clipboard::history::ClipRow;
use crate::compositor::Toplevel;
use crate::keys::Key;
use crate::launcher::config::LauncherConfig;
use crate::launcher::desktop::DesktopAction;
use crate::launcher::history::History;
use crate::launcher::matching::{Mode, Source};
use crate::launcher::model::{Activation, Outcome};
use crate::launcher::processes::ProcRow;
use crate::launcher::scan::Catalog;
use crate::launcher::view::tests::{NOW, app, draw_in, snapshot_with_shapes, tool_text};
use crate::launcher::view::{BoxLayout, Click, SEARCH_ICON, fit, hit, launcher_layout};
use crate::list::{Boxed, ShapeKind};
use alpheus_common::launcher_ipc::DmenuFlags;

fn catalog() -> Catalog {
    let mut browser = app("browser.desktop", "Browser", Some("Web Browser"), "browser %u");
    browser.comment = Some("Browse the web".into());
    browser.actions = vec![DesktopAction { key: "new-window".into(), name: "New Window".into(), exec: "browser --new-window".into() }];
    Catalog {
        apps: vec![
            app("files.desktop", "Files", Some("File Manager"), "files"),
            browser,
            app("editor.desktop", "Editor", Some("Text Editor"), "editor"),
        ],
        commands: vec!["btop".into()],
    }
}

fn windows() -> Vec<Toplevel> {
    vec![Toplevel {
        selector: "id:1".into(),
        class: "editor".into(),
        title: "Notes — editor".into(),
        workspace: "2".into(),
        focused: false,
    }]
}

/// The launcher open on its apps and one window, in the box the panel sizes on a 232 x 49 output.
fn panel_launcher() -> (Launcher, BoxLayout) {
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    let b = launcher_layout(232, 49, l.has_modes());
    fit(&mut l, &b);
    (l, b)
}

/// The index of the first row of `text` holding `needle`.
fn row_of(text: &[String], needle: &str) -> usize {
    text.iter().position(|r| r.contains(needle)).unwrap_or_else(|| panic!("no row holds {needle:?}: {text:#?}"))
}

#[test]
fn all_mode_draws_tabs_two_line_rows_and_card() {
    let (l, b) = panel_launcher();
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    for tab in [" All ", " Apps ", " Windows ", " Commands "] {
        assert!(text[2].contains(tab), "the modes are the tabs: {text:#?}");
    }
    // The ranker lists the apps by name, then the window.
    let first = row_of(&text, "Browser");
    assert!(text[first + 1].contains("Web Browser"), "the description under the name: {text:#?}");
    assert!(text[first].find("Browser") < Some(20), "the list at the left: {text:#?}");
    let card: Vec<&str> = text.iter().map(|r| r.get(62..).unwrap_or("")).collect();
    assert!(card.iter().any(|r| r.contains("Browser")) && card.iter().any(|r| r.contains("Open")), "the selected app's card: {text:#?}");
    insta::assert_snapshot!("all_mode", snapshot_with_shapes(&rows));
}

#[test]
fn windows_mode_rows_show_workspace() {
    let (mut l, b) = panel_launcher();
    l.key(Key::Tab);
    l.key(Key::Tab);
    assert_eq!(l.mode, Mode::Windows);
    let text = tool_text(&draw_in(&l, &b));
    let row = row_of(&text, "Notes — editor");
    assert!(text[row + 1].contains("2 · editor"), "workspace, then class: {text:#?}");
}

#[test]
fn a_desktop_action_is_a_card_action() {
    let (l, b) = panel_launcher();
    let text = tool_text(&draw_in(&l, &b));
    let card: Vec<&str> = text.iter().map(|r| r.get(62..).unwrap_or("")).collect();
    assert!(card.iter().any(|r| r.contains("Browser")), "the selected app titles the card: {text:#?}");
    assert!(card.iter().any(|r| r.contains("New Window")), "its .desktop action is listed in the card: {text:#?}");
}

#[test]
fn the_calculator_row_is_first_in_all() {
    let (mut l, b) = panel_launcher();
    for c in "2+2".chars() {
        l.key(Key::Char(c));
    }
    let text = tool_text(&draw_in(&l, &b));
    let calc = row_of(&text, "= 4");
    assert!(text[calc + 1].contains("calculator"), "{text:#?}");
    assert!(text.iter().take(calc).all(|r| !r.contains("Files") && !r.contains("Browser")), "no app above it: {text:#?}");
}

#[test]
fn a_click_on_a_tab_switches_mode() {
    let (l, b) = panel_launcher();
    let text = tool_text(&draw_in(&l, &b));
    // The ring's column and row come back in: the box's cell is the text's plus one.
    let (row, column) = (3, text[2].find(" Windows ").unwrap() as u16 + 2);
    assert_eq!(hit(&l, &b, column + 1, row), Some(Click::Mode(Mode::Windows)));
}

#[test]
fn a_click_on_a_row_selects_it() {
    let (l, b) = panel_launcher();
    let text = tool_text(&draw_in(&l, &b));
    let second = row_of(&text, "Editor") as u16;
    assert_eq!(hit(&l, &b, 10, second + 1), Some(Click::Result(1)), "the row's first line");
    assert_eq!(hit(&l, &b, 10, second + 2), Some(Click::Result(1)), "its second line");
}

// --- the reduced panel: variants without descriptions or actions (spec "Calls left to the builder") ---

/// `l` in the panel's box, its page fitted as the panel does.
fn in_panel(mut l: Launcher) -> (Launcher, BoxLayout) {
    let b = launcher_layout(232, 49, l.has_modes());
    fit(&mut l, &b);
    (l, b)
}

fn type_text(l: &mut Launcher, text: &str) {
    for c in text.chars() {
        l.key(Key::Char(c));
    }
}

/// Whether the box keeps a row for the tab strip: the line under it is the third row inside the
/// ring, the second without it.
fn has_tab_row(rows: &Boxed, b: &BoxLayout) -> bool {
    assert_eq!(b.tabs, rows.separators.first() == Some(&3), "the layout and the drawing agree: {:?}", rows.separators);
    rows.separators.first() == Some(&3)
}

/// Whether the box draws a detail card.
fn has_card(rows: &Boxed) -> bool {
    rows.shapes.iter().any(|s| s.kind == ShapeKind::Card)
}

#[test]
fn dmenu_rows_are_one_line_and_have_no_card() {
    let lines = ["alpha", "beta", "gamma"].map(String::from).to_vec();
    let (l, b) = in_panel(Launcher::for_dmenu(LauncherConfig::default(), None, lines, DmenuFlags::default()));
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    let first = row_of(&text, "alpha");
    assert_eq!((row_of(&text, "beta"), row_of(&text, "gamma")), (first + 1, first + 2), "one line each: {text:#?}");
    assert!(!has_card(&rows), "no description, no action: nothing for a card: {text:#?}");
    assert!(!has_tab_row(&rows, &b), "one mode, no tab row: {text:#?}");
}

#[test]
fn password_draws_bullets_only() {
    let flags = DmenuFlags { password: true, ..DmenuFlags::default() };
    let (mut l, b) = in_panel(Launcher::for_dmenu(LauncherConfig::default(), None, vec![], flags));
    type_text(&mut l, "hunter2");
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    assert!(text[0].contains("•••••••"), "one bullet per character: {text:#?}");
    assert!(!snapshot_with_shapes(&rows).contains("hunter2"), "the text is never drawn");
    assert!(text[3..].iter().all(|r| r.trim().is_empty() || r.contains("Esc")), "no row, no \"no match\": {text:#?}");
}

#[test]
fn the_switcher_has_no_tab_strip() {
    let (l, b) = in_panel(Launcher::for_windows(LauncherConfig::default(), windows()));
    assert!(l.is_switcher());
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    assert!(text[0].contains(SEARCH_ICON), "the panel's field: {text:#?}");
    assert!(!has_tab_row(&rows, &b), "one mode, no tab row: {text:#?}");
    assert!(text.iter().any(|r| r.contains("Notes — editor")), "{text:#?}");
}

#[test]
fn clipboard_rows_are_one_line() {
    let row = |id: u64, text: &str| ClipRow { id, preview: text.into(), first: text.into(), more_lines: 0, pinned: false };
    let (l, b) = in_panel(Launcher::for_clipboard(LauncherConfig::default(), vec![row(1, "first copy"), row(2, "second copy")]));
    let text = tool_text(&draw_in(&l, &b));
    assert!(text[0].contains(SEARCH_ICON), "the panel's field: {text:#?}");
    assert_eq!(row_of(&text, "second copy"), row_of(&text, "first copy") + 1, "one line each: {text:#?}");
}

#[test]
fn the_kill_list_cards_its_signals() {
    let proc = ProcRow { pid: 100, start: 1, name: "editor".into(), cmdline: "editor --flag".into(), rss_kb: 2048, cpu_pct: None };
    let (l, b) = in_panel(Launcher::for_processes(LauncherConfig::default(), vec![proc]));
    let text = tool_text(&draw_in(&l, &b));
    let row = row_of(&text, "editor");
    assert!(text[row + 1].contains("100 · 2 MB"), "pid and memory under the name: {text:#?}");
    let card: Vec<&str> = text.iter().map(|r| r.get(62..).unwrap_or("")).collect();
    assert!(
        card.iter().any(|r| r.contains("Quit")) && card.iter().any(|r| r.contains("Force kill")),
        "the signals are the card's actions: {text:#?}"
    );
}

#[test]
fn calc_alone_shows_its_answer() {
    let (mut l, b) = in_panel(Launcher::for_calc(LauncherConfig::default()));
    type_text(&mut l, "2+2");
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    assert!(text[0].contains(SEARCH_ICON), "the panel's field: {text:#?}");
    assert!(text.iter().any(|r| r.contains("= 4")), "{text:#?}");
    assert!(!has_tab_row(&rows, &b), "one mode, no tab row: {text:#?}");
}

// --- the card's picked action (spec "The launcher": →/← pick as the Tools menu's options do) ---

/// What Enter hands out for the selected row.
fn enter(l: &mut Launcher) -> Outcome {
    l.key(Key::Enter)
}

fn app_action(action: Option<usize>) -> Outcome {
    Outcome::Activate(Activation::App { index: 1, action })
}

#[test]
fn right_picks_the_next_card_action() {
    let (mut l, _) = panel_launcher();
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::App(1)), "Browser, which has one action");
    assert_eq!(l.card_action(), 0, "the main one first");
    l.key(Key::Right);
    assert_eq!(l.card_action(), 1, "its first desktop action");
    l.key(Key::Right);
    assert_eq!(l.card_action(), 1, "no further");
    l.key(Key::Left);
    assert_eq!(l.card_action(), 0);
}

#[test]
fn enter_runs_the_picked_action() {
    let (mut l, _) = panel_launcher();
    assert_eq!(enter(&mut l), app_action(None), "the main Exec");
    l.key(Key::Right);
    assert_eq!(enter(&mut l), app_action(Some(0)), "the picked .desktop action");
}

#[test]
fn a_new_selection_drops_the_pick() {
    let (mut l, _) = panel_launcher();
    l.key(Key::Right);
    l.key(Key::Down);
    l.key(Key::Up);
    assert_eq!(l.card_action(), 0);
    assert_eq!(enter(&mut l), app_action(None));
}

#[test]
fn the_picked_action_is_banded_and_the_footer_offers_the_pick() {
    let (mut l, b) = panel_launcher();
    // The one-row bands inside the card: the picked action's line.
    let bands = |l: &Launcher| -> Vec<usize> {
        draw_in(l, &b).shapes.iter().filter(|s| s.kind == ShapeKind::Band && s.rows == 1 && s.col > 60).map(|s| s.row).collect()
    };
    let before = bands(&l);
    assert_eq!(before.len(), 1, "the main action is picked at first");
    let text = tool_text(&draw_in(&l, &b));
    assert!(text.last().unwrap().contains("Actions"), "→ Actions in the footer: {text:#?}");
    l.key(Key::Right);
    let after = bands(&l);
    assert_eq!((after.len(), after[0]), (1, before[0] + 1), "the band moved to the next action line");
    let (l, b) = in_panel(Launcher::for_calc(LauncherConfig::default()));
    assert!(!tool_text(&draw_in(&l, &b)).last().unwrap().contains("Actions"), "no action to pick, no offer");
}

#[test]
fn the_clipboard_card_wraps_the_copy() {
    let copy = "first words of a long copied text that goes on and on and on until it must wrap onto a second line of the card";
    let row = ClipRow { id: 1, preview: copy.into(), first: copy.into(), more_lines: 0, pinned: false };
    let (l, b) = in_panel(Launcher::for_clipboard(LauncherConfig::default(), vec![row]));
    let text = tool_text(&draw_in(&l, &b));
    let card: Vec<&str> = text.iter().map(|r| r.get(62..).unwrap_or("")).filter(|r| !r.trim().is_empty()).collect();
    assert!(
        card.iter().any(|r| r.contains("first words")) && card.iter().any(|r| r.contains("until")),
        "the copy wrapped in the card: {text:#?}"
    );
}

#[test]
fn a_one_mode_box_loses_the_tab_row() {
    let tabbed = launcher_layout(232, 49, true);
    let bare = launcher_layout(232, 49, false);
    assert_eq!(tabbed.rows, bare.rows + 1, "the box is a line shorter");
    assert_eq!(pane_lines(&tabbed), pane_lines(&bare), "the panes keep their lines");
    let (l, b) = in_panel(Launcher::for_dmenu(LauncherConfig::default(), None, vec!["alpha".into()], DmenuFlags::default()));
    assert!(!b.tabs && b.rows == bare.rows);
    let text = tool_text(&draw_in(&l, &b));
    assert!(text[1].trim().is_empty(), "the blank row under the field: {text:#?}");
    assert!(text[3].contains("alpha"), "the list starts right under the line: {text:#?}");
}

#[test]
fn rows_caps_the_results_listed() {
    let apps: Vec<_> = (0..10).map(|i| app(&format!("a{i}.desktop"), &format!("Item {i}"), None, "x")).collect();
    let mut l = Launcher::for_apps(LauncherConfig { rows: 3, ..LauncherConfig::default() }, Vec::new(), History::empty(200), NOW);
    l.set_catalog(Catalog { apps, commands: vec![] });
    let b = launcher_layout(232, 49, true);
    fit(&mut l, &b);
    let text = tool_text(&draw_in(&l, &b));
    let listed = text.iter().filter(|r| r.get(..60).is_some_and(|r| r.contains("Item "))).count();
    assert_eq!(listed, 3, "{text:#?}");
}

#[test]
fn launcher_rows_mark_the_match() {
    let (mut l, b) = panel_launcher();
    type_text(&mut l, "edt");
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    let y = row_of(&text, "Editor");
    let x = text[y].find("Editor").unwrap();
    let styles: Vec<char> = rows.rows[y].styles().chars().collect();
    let marked: String =
        text[y].chars().skip(x).take(6).zip(styles.iter().skip(x)).filter(|(_, s)| **s == Style::ACCENT.code()).map(|(c, _)| c).collect();
    assert_eq!(marked, "Edt", "the characters the query matched are in the accent: {}", rows.rows[y].styles());
}

#[test]
fn marks_follow_the_visible_page_only() {
    let apps: Vec<_> = (0..40).map(|i| app(&format!("a{i}.desktop"), &format!("Item {i}"), None, "x")).collect();
    let mut l = Launcher::for_apps(LauncherConfig { rows: 5, ..LauncherConfig::default() }, Vec::new(), History::empty(200), NOW);
    l.set_catalog(Catalog { apps, commands: vec![] });
    fit(&mut l, &launcher_layout(232, 49, true));
    type_text(&mut l, "item");
    assert!(!l.row_marks(0).is_empty(), "the first page is marked");
    assert!(l.row_marks(30).is_empty(), "a row off the page is not");
    for _ in 0..30 {
        l.key(Key::Down);
    }
    assert!(l.top > 0 && !l.row_marks(l.top).is_empty(), "the page that scrolled in is marked");
    assert!(l.row_marks(0).is_empty(), "the one that scrolled out is freed");
}
