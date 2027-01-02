//! The launcher's modes drawn as the command panel, on anonymised fixtures.

use crate::matching::mode::Mode;
use crate::matching::source::Source;
use crate::state::activation::Activation;
use crate::state::outcome::Outcome;
use crate::tools::catalog::clip::Clip;
use crate::view::box_layout::{BoxLayout, launcher_layout};
use crate::view::click::{Click, hit};
use crate::view::glyph_check::GlyphCheck;
use crate::view::icons::{PIN_ICON, SEARCH_ICON};
use crate::view::panel::Launcher;
use crate::view::panel::launcher::*;
use crate::view::panel::launcher_text::{empty, hints};
use crate::view::panel::{fit, pane_lines};
use crate::view::render::render_with;
use crate::view::tests::panel::draw_in;
use crate::view::tests::render::{
    NOW, app, assert_no_raw_hostile_characters, clip_box, clip_row, kill_box, snapshot_with_shapes, tool_text,
};
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::text_width;
use alpheus_bar::widgets::boxed::{Boxed, ShapeKind};
use alpheus_compositor::state::toplevel::Toplevel;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_ipc::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_launcher_kit::clipboard::history::clip_row::ClipRow;
use alpheus_launcher_kit::desktop::desktop_action::DesktopAction;
use alpheus_launcher_kit::processes::proc_row::ProcRow;
use alpheus_launcher_kit::scan::catalog::Catalog;
use alpheus_launcher_kit::usage::history::History;
use alpheus_surface::keys::key::Key;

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
        pid: None,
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
    assert!(
        text.iter().take(calc).filter(|r| !r.contains("Apps")).all(|r| !r.contains("Files") && !r.contains("Browser")),
        "no app above it: {text:#?}"
    );
}

#[test]
fn a_click_on_a_tab_switches_mode() {
    let (l, b) = panel_launcher();
    let text = tool_text(&draw_in(&l, &b));
    // The ring's column and row come back in: the box's cell is the text's plus one.
    let (row, column) = (3, text[2].find(" Windows ").unwrap() as u16 + 2);
    assert_eq!(hit(&l, &b, column + 1, row, 0), Some(Click::Mode(Mode::Windows)));
}

#[test]
fn a_click_on_a_row_selects_it() {
    let (l, b) = panel_launcher();
    let text = tool_text(&draw_in(&l, &b));
    let second = row_of(&text, "Editor") as u16;
    assert_eq!(hit(&l, &b, 10, second + 1, 0), Some(Click::Result(1)), "the row's first line");
    assert_eq!(hit(&l, &b, 10, second + 2, 0), Some(Click::Result(1)), "its second line");
}

// --- the reduced panel: variants without descriptions or actions ---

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
fn dmenu_columns_draw_a_description_and_a_card_and_answer_the_whole_line() {
    let line = "web-1\tthe front server\thidden";
    let flags = DmenuFlags { columns: true, ..DmenuFlags::default() };
    let lines = vec![line.into(), "plain".into()];
    let (mut l, b) = in_panel(Launcher::for_dmenu(LauncherConfig::default(), None, lines, flags));
    let rows = draw_in(&l, &b);
    assert!(has_card(&rows));
    let text = tool_text(&rows);
    let shown = text.join("\n");
    assert!(shown.contains("web-1") && shown.contains("Choose"), "{text:#?}");
    assert_eq!(shown.matches("the front server").count(), 2, "the row and the card: {text:#?}");
    assert!(!shown.contains("hidden"), "a third column is answered, never drawn: {text:#?}");
    assert_eq!(enter(&mut l), Outcome::Activate(Activation::Choose { text: line.into(), line: Some(0) }));
    // The description is searched too, and no mark falls outside the title.
    type_text(&mut l, "front");
    assert_eq!(enter(&mut l), Outcome::Activate(Activation::Choose { text: line.into(), line: Some(0) }));
    assert!(tool_text(&draw_in(&l, &b)).join("\n").contains("web-1"));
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
    let row =
        |id: u64, text: &str| ClipRow { id, preview: text.into(), first: text.into(), more_lines: 0, line_break: false, pinned: false };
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

// --- the card's picked action (→/← pick as the Tools menu's options do) ---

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
    let row = ClipRow { id: 1, preview: copy.into(), first: copy.into(), more_lines: 0, line_break: false, pinned: false };
    let (l, b) = in_panel(Launcher::for_clipboard(LauncherConfig::default(), vec![row]));
    let text = tool_text(&draw_in(&l, &b));
    let card: Vec<&str> = text.iter().map(|r| r.get(62..).unwrap_or("")).filter(|r| !r.trim().is_empty()).collect();
    assert!(
        card.iter().any(|r| r.contains("first words")) && card.iter().any(|r| r.contains("until")),
        "the copy wrapped in the card: {text:#?}"
    );
}

#[test]
fn a_long_copy_fills_the_card_down_to_its_actions() {
    let copy = (0..120).map(|n| format!("word{n:03}")).collect::<Vec<_>>().join(" ");
    let row = ClipRow { id: 1, preview: copy.clone(), first: copy, more_lines: 0, line_break: false, pinned: false };
    let (l, b) = in_panel(Launcher::for_clipboard(LauncherConfig::default(), vec![row]));
    let text = tool_text(&draw_in(&l, &b));
    let card: Vec<&str> = text.iter().map(|r| r.get(62..).unwrap_or("")).collect();
    let lines = card.iter().filter(|r| r.contains("word")).count();
    assert!(lines > 3, "more than a card's usual three lines: {text:#?}");
    for action in ["Copy", "Pin", "Forget"] {
        assert!(card.iter().any(|r| r.contains(action)), "{action} kept under the copy: {text:#?}");
    }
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

// --- what the list view's tests pinned, kept on the panel ---

#[test]
fn hostile_names_never_misalign_the_panel() {
    fn check(l: &mut Launcher, columns: u16) {
        let b = launcher_layout(columns, 49, l.has_modes());
        fit(l, &b);
        let rows = draw_in(l, &b);
        for r in &rows.rows {
            assert!(r.cells().iter().all(|c| !c.ch.is_control() || c.ch == alpheus_bar::layout::grid::cell::CONT), "{:?}", r.text());
            assert!(!r.text().contains(['\u{2028}', '\u{2029}']), "{:?}", r.text());
        }
        assert_no_raw_hostile_characters(&rows);
    }

    let hostile = [
        "x".repeat(300),
        "tab\there\nnewline\u{1b}[31m escape".to_string(),
        "\u{202e}reversed\u{200e} bidi \u{2066}isolate\u{2069}".to_string(),
        "日本語のアプリケーション名前がとても長い場合".to_string(),
        "🦀🦀🦀 crab 🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀🦀".to_string(),
        "\u{2028}line\u{2029}para".to_string(),
    ];
    let mut c = catalog();
    for (i, h) in hostile.iter().enumerate() {
        let mut e = app(&format!("h{i}.desktop"), h, Some(h), h);
        e.comment = Some(h.clone());
        e.actions = vec![DesktopAction { key: "a".into(), name: h.clone(), exec: "x".into() }];
        c.apps.push(e);
        c.commands.push(h.clone());
    }
    let mut w = windows();
    for h in &hostile {
        w.push(Toplevel { selector: "id:9".into(), class: h.clone(), title: h.clone(), workspace: h.clone(), focused: false, pid: None });
    }
    for columns in [24u16, 40, 61, 99, 200] {
        for mode_keys in [&[][..], &[Key::Tab][..], &[Key::Tab, Key::Tab][..], &[Key::BackTab][..]] {
            let mut l = Launcher::for_apps(LauncherConfig::default(), w.clone(), History::empty(200), NOW);
            l.set_catalog(c.clone());
            for k in mode_keys {
                l.key(*k);
            }
            for _ in 0..l.results.len() {
                check(&mut l, columns);
                l.key(Key::Down);
            }
        }
        let mut s = Launcher::for_script(LauncherConfig::default(), Some(hostile[1].clone()), hostile.to_vec());
        type_text(&mut s, &hostile[0]);
        check(&mut s, columns);
        s.key(Key::CtrlU);
        check(&mut s, columns);
    }
}

#[test]
fn an_error_row_reads_error_in_the_error_style() {
    let (mut l, b) = panel_launcher();
    type_text(&mut l, "1/0");
    let rows = draw_in(&l, &b);
    let y = row_of(&tool_text(&rows), "error: division by zero");
    assert!(rows.rows[y].styles().contains(Style::ERROR.code()), "{}", rows.rows[y].styles());
}

#[test]
fn the_clear_row_reads_its_question() {
    let (mut l, b) = in_panel(clip_box(vec![clip_row(1, "milk", "milk", 0, false)]));
    let text = tool_text(&draw_in(&l, &b));
    let clear = &text[row_of(&text, "Clear history")];
    assert!(clear.contains("pins kept"), "{clear}");
    l.selected = 1;
    l.key(Key::Enter);
    let text = tool_text(&draw_in(&l, &b));
    assert!(text.iter().any(|r| r.contains("Clear? ⏎")) && !text.iter().any(|r| r.contains("Clear history")), "{text:#?}");
}

#[test]
fn a_force_kill_question_replaces_the_row_and_the_footer() {
    let (mut l, b) = in_panel(kill_box());
    l.set_now(std::time::Instant::now());
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Asked);
    let text = tool_text(&draw_in(&l, &b));
    assert!(text.iter().any(|r| r.contains("Force kill firefox? Enter again")), "{text:#?}");
    assert!(text.iter().any(|r| r.contains("sleep")), "the other rows stay");
    assert!(text.iter().any(|r| r.contains("Cancel")), "the footer offers Cancel: {text:#?}");
}

#[test]
fn a_signalled_row_is_dim_and_says_what_it_was_sent() {
    use alpheus_launcher_kit::processes::sig::Sig;
    let (mut l, b) = in_panel(kill_box());
    l.signal_result(4242, Sig::Term, Ok(()));
    l.signal_result(77, Sig::Kill, Ok(()));
    let text = tool_text(&draw_in(&l, &b));
    assert!(text[row_of(&text, "firefox")].contains("asked to quit"), "{text:#?}");
    assert!(text[row_of(&text, "sleep")].contains("killed"), "{text:#?}");
}

#[test]
fn an_empty_list_says_why() {
    for (query, hint) in [("?", "type to search the web"), (":", "type a symbol name"), ("$", "type a command to run in a shell")] {
        let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
        assert!(l.catalog.is_none());
        let b = launcher_layout(232, 49, true);
        fit(&mut l, &b);
        type_text(&mut l, query);
        let text = tool_text(&draw_in(&l, &b)).join("\n");
        assert!(text.contains(hint) && !text.contains("scanning"), "{query}: {text}");
    }
    let (l, b) = in_panel(clip_box(vec![]));
    assert!(tool_text(&draw_in(&l, &b)).iter().any(|r| r.contains("the clipboard history is empty")));
    let (l, b) = in_panel(Launcher::for_processes(LauncherConfig::default(), vec![]));
    assert!(tool_text(&draw_in(&l, &b)).iter().any(|r| r.contains("no process")));
    let (l, b) = in_panel(Launcher::for_calc(LauncherConfig::default()));
    assert!(tool_text(&draw_in(&l, &b)).iter().any(|r| r.contains("type an expression")));
    let (l, b) = in_panel(Launcher::for_windows(LauncherConfig::default(), Vec::new()));
    assert!(tool_text(&draw_in(&l, &b)).iter().any(|r| r.contains("no window open")));
    let (l, b) = in_panel(Launcher::for_apps(LauncherConfig::default(), Vec::new(), History::empty(200), NOW));
    assert!(tool_text(&draw_in(&l, &b)).iter().any(|r| r.contains("scanning")));
}

#[test]
fn the_history_and_the_kill_list_have_their_placeholders() {
    let (mut l, b) = in_panel(clip_box(vec![clip_row(1, "milk", "milk", 0, false)]));
    assert!(tool_text(&draw_in(&l, &b))[0].contains("type to filter the clipboard history"));
    type_text(&mut l, "m");
    assert!(!tool_text(&draw_in(&l, &b))[0].contains("type to filter"));
    let (l, b) = in_panel(kill_box());
    assert!(tool_text(&draw_in(&l, &b))[0].contains("type to filter the processes"));
}

#[test]
fn a_history_row_shows_its_first_line_its_hidden_lines_and_its_pin() {
    let (l, b) = in_panel(clip_box(vec![
        clip_row(1, "fn main second line", "fn main", 2, true),
        clip_row(2, "plain", "plain", 0, false),
        clip_row(3, "one more", "one more", 1, false),
    ]));
    let text = tool_text(&draw_in(&l, &b));
    let (r0, r1, r2) = (&text[row_of(&text, "fn main")], &text[row_of(&text, "plain")], &text[row_of(&text, "one more")]);
    assert!(r0.contains("+2 lines") && r0.contains(PIN_ICON), "{r0}");
    assert!(!r0.contains("second line"), "only the first line is shown: {r0}");
    assert!(!r1.contains("lines") && !r1.contains(PIN_ICON), "{r1}");
    assert!(r2.contains("+1 line") && !r2.contains("+1 lines"), "{r2}");
}

#[test]
fn with_nothing_selected_no_row_is_banded() {
    let (mut l, b) = in_panel(kill_box());
    l.key(Key::Down);
    let bands = |l: &Launcher| draw_in(l, &b).shapes.iter().filter(|s| s.kind == ShapeKind::Band).count();
    assert_eq!(bands(&l), 1, "the second row is banded");
    let row = |pid, name: &str| ProcRow { pid, start: 1, name: name.into(), cmdline: String::new(), rss_kb: 1, cpu_pct: Some(0.0) };
    l.set_procs(vec![row(4242, "firefox"), row(9, "browser")]);
    assert!(l.selection_lost());
    assert_eq!(bands(&l), 0, "no band when nothing is selected");
}

/// The card's cells (right of the list), blank rows left out.
fn card_text(l: &Launcher, b: &BoxLayout) -> Vec<String> {
    tool_text(&draw_in(l, b)).iter().map(|r| r.get(62..).unwrap_or("").trim().to_string()).filter(|r| !r.is_empty()).collect()
}

#[test]
fn the_window_card_shows_its_own_class_never_the_linked_apps_name() {
    let (mut l, b) = panel_launcher();
    l.key(Key::Tab);
    l.key(Key::Tab);
    assert_eq!(l.mode, Mode::Windows);
    let card = card_text(&l, &b);
    assert!(card.iter().any(|r| r == "editor"), "the class a client chose, as is: {card:#?}");
    assert!(!card.iter().any(|r| r == "Editor"), "not the linked app's name: {card:#?}");
    let mut w = windows();
    w[0].class = "unknown-app".into();
    let (mut l, b) = in_panel(Launcher::for_apps(LauncherConfig::default(), w, History::empty(200), NOW));
    l.set_catalog(catalog());
    l.key(Key::Tab);
    l.key(Key::Tab);
    let card = card_text(&l, &b);
    assert!(card.iter().any(|r| r == "unknown-app"), "no linked app: the class itself: {card:#?}");
}

#[test]
fn a_title_made_only_of_zero_width_characters_falls_back_to_the_class() {
    let mut w = windows();
    w[0].title = "\u{200e}\u{200f}\u{2066}\u{2069}".into();
    let (mut l, b) = in_panel(Launcher::for_apps(LauncherConfig::default(), w, History::empty(200), NOW));
    l.set_catalog(catalog());
    l.key(Key::Tab);
    l.key(Key::Tab);
    let text = tool_text(&draw_in(&l, &b));
    assert!(text[row_of(&text, "2 · editor")].contains("editor"), "{text:#?}");
    let card = card_text(&l, &b);
    assert_eq!(card.first().map(String::as_str), Some("editor"), "the card's title falls back to the class: {card:#?}");
}

#[test]
fn the_command_card_shows_the_full_path_when_known() {
    let dir = alpheus_base::files::testing::TempDir::new("view-command-path");
    std::fs::write(dir.join("btop"), b"").unwrap();
    let (mut l, b) = panel_launcher();
    l.path_dirs = vec![dir.to_path_buf()];
    type_text(&mut l, ">btop");
    let card = card_text(&l, &b);
    let expected = dir.join("btop").display().to_string();
    assert!(!card.iter().any(|r| r.contains("command on $PATH")), "a real path was resolved: {card:#?}");
    // The card is narrow: a long $TMPDIR path is cut, its prefix stays verbatim.
    assert!(card.iter().any(|r| r.contains(&expected[..20.min(expected.len())])), "{card:#?}\nexpected a prefix of {expected:?}");
}

#[test]
fn an_empty_copy_leaves_the_copy_actions_out_of_the_card() {
    let config = LauncherConfig { copy: None, ..LauncherConfig::default() };
    let (mut l, b) = in_panel(Launcher::for_apps(config, windows(), History::empty(200), NOW));
    type_text(&mut l, "2+2");
    assert!(l.selected_hit().is_some_and(|h| h.source == Source::Calc));
    let card = card_text(&l, &b);
    assert!(card.iter().all(|r| !r.contains("Copy")), "{card:#?}");
    let (mut l, b) = panel_launcher();
    type_text(&mut l, "2+2");
    assert!(card_text(&l, &b).iter().any(|r| r.contains("Copy")), "with a copy command the actions are there");
}

/// `hints(l)` as one line: each hint's keys joined with `+`, then its label.
fn footer(l: &Launcher) -> String {
    hints(l).iter().map(|(keys, label)| format!("{} {label}", keys.join("+"))).collect::<Vec<_>>().join(", ")
}

#[test]
fn the_footer_names_what_enter_does_for_each_source_and_fits_the_narrowest_box() {
    let (mut l, _) = panel_launcher();
    // The apps come first, the browser (with a .desktop action) on top.
    assert_eq!(footer(&l), "⏎ Open, → Actions, Tab Mode, Esc Close");
    l.key(Key::Tab);
    l.key(Key::Tab);
    assert_eq!(l.mode, Mode::Windows);
    assert_eq!(footer(&l), "⏎ Focus, Ctrl+K Actions, Tab Mode, Esc Close", "no Ctrl+Enter on a window");
    let (mut plain, _) = panel_launcher();
    type_text(&mut plain, "editor");
    assert_eq!(footer(&plain), "⏎ Open, Ctrl+K Actions, Tab Mode, Esc Close", "an app without desktop actions");
    let mut all = Vec::new();
    all.push(footer(&l));

    let (mut c, _) = panel_launcher();
    type_text(&mut c, ">btop");
    assert_eq!(footer(&c), "⏎ Run, Ctrl+⏎ Detached, Tab Mode, Esc Close");
    all.push(footer(&c));

    let (mut shell, _) = panel_launcher();
    type_text(&mut shell, "$ ls");
    assert_eq!(footer(&shell), "⏎ Run, Ctrl+⏎ In terminal, Tab Mode, Esc Close");
    all.push(footer(&shell));

    let (mut calc, _) = panel_launcher();
    type_text(&mut calc, "2+2");
    assert_eq!(footer(&calc), "⏎ Copy, Ctrl+⏎ Copy all, Tab Mode, Esc Close");
    all.push(footer(&calc));
    let mut bare = Launcher::for_calc(LauncherConfig::default());
    type_text(&mut bare, "2+2");
    assert_eq!(footer(&bare), "⏎ Copy, Ctrl+⏎ Copy all, Esc Close", "a lone calculator has no modes to cycle");
    let mut none = Launcher::for_calc(LauncherConfig { copy: None, ..LauncherConfig::default() });
    type_text(&mut none, "2+2");
    assert_eq!(footer(&none), "Esc Close", "no Copy with `copy = []`");
    all.push(footer(&bare));

    for copy in [Some(alpheus_common::exec::argv::Argv::fixed(&["wl-copy"])), None] {
        let row = ClipRow { id: 1, preview: "text".into(), first: "text".into(), more_lines: 0, line_break: false, pinned: false };
        let clip = Launcher::for_clipboard(LauncherConfig { copy, ..LauncherConfig::default() }, vec![row]);
        assert_eq!(footer(&clip), "⏎ Copy, Ctrl+⏎ Pin, Del Forget, Esc Close");
        all.push(footer(&clip));
    }

    let switcher = Launcher::for_windows(LauncherConfig::default(), windows());
    assert_eq!(footer(&switcher), "⏎ Focus, Tab Next, Esc Close", "Tab walks the windows, there is no mode");
    all.push(footer(&switcher));

    let flags = DmenuFlags { password: true, ..DmenuFlags::default() };
    let password = Launcher::for_dmenu(LauncherConfig::default(), None, vec![], flags);
    assert_eq!(footer(&password), "Esc Close");

    for text in all {
        // Inside the ring, in the narrowest box (`BOX_COLUMNS`), with a two-cell gap between hints.
        assert!(text.chars().count() + 2 * text.matches(", ").count() <= 58, "{text:?} must fit 58 cells");
    }
}

#[test]
fn a_tool_row_in_all_has_its_tools_glyph_as_a_tile() {
    use crate::tools::catalog::Catalog;
    use crate::tools::catalog::context::Context;
    use crate::view::tests::render::TOOLS_CFG;
    let config = LauncherConfig::from_text(TOOLS_CFG).unwrap();
    let tools = Catalog::build(&config.tools, &Context::default(), &mut |_| {});
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    l.set_tools(tools);
    let b = launcher_layout(232, 49, true);
    fit(&mut l, &b);
    type_text(&mut l, "lock now");
    assert!(matches!(l.selected_hit().map(|h| h.source), Some(Source::Tool(_))), "the tool row is selected");
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    row_of(&text, "Lock now");
    assert!(rows.shapes.iter().any(|s| s.kind == ShapeKind::Band), "the flat selection stays: {}", snapshot_with_shapes(&rows));
    assert!(
        rows.shapes.iter().any(|s| s.glyph.is_some_and(|(g, _, _)| g == 'L')),
        "the tile draws the entry's glyph: {}",
        snapshot_with_shapes(&rows)
    );
}

#[test]
fn a_window_row_marks_the_name_it_draws() {
    let mut w = windows();
    w[0].title = "\u{200e}\u{200f}".into();
    let (mut l, b) = in_panel(Launcher::for_apps(LauncherConfig::default(), w, History::empty(200), NOW));
    l.set_catalog(catalog());
    l.key(Key::Tab);
    l.key(Key::Tab);
    type_text(&mut l, "edt");
    assert!(matches!(l.selected_hit().map(|h| h.source), Some(Source::Window(_))), "the window matches by its class");
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    let y = text.iter().position(|r| r.contains("editor") && !r.contains("2 ·")).expect("the window's name line");
    let x = text[y].find("editor").unwrap();
    let styles: Vec<char> = rows.rows[y].styles().chars().collect();
    let marked: String =
        text[y].chars().skip(x).take(6).zip(styles.iter().skip(x)).filter(|(_, s)| **s == Style::ACCENT.code()).map(|(c, _)| c).collect();
    assert_eq!(marked, "edt", "the class the row falls back to carries the marks: {}", rows.rows[y].styles());
}

/// The `:` prefix open on `query`, with `history` behind it, drawn in the panel.
fn symbol_rows(history: &str, query: &str) -> Vec<String> {
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::parse(history, 200, NOW), NOW);
    l.set_catalog(catalog());
    let b = launcher_layout(232, 49, true);
    fit(&mut l, &b);
    type_text(&mut l, query);
    tool_text(&draw_in(&l, &b))
}

#[test]
fn a_symbol_row_shows_the_language_that_matched() {
    // Only the French name starts with `non egal`.
    let text = symbol_rows("", ":non egal");
    let first = row_of(&text, "non égal");
    assert!(text[first].contains("U+2260"), "the code point of a Unicode row: {text:#?}");
    assert!(!text.iter().any(|r| r.contains("not equal to")), "{text:#?}");
    let text = symbol_rows("", ":not equal");
    assert!(text[row_of(&text, "not equal to")].contains("U+2260"), "{text:#?}");
    assert!(!text.iter().any(|r| r.contains("non égal")), "{text:#?}");
    // An emoji row has no code point; its description says what it is.
    let text = symbol_rows("", ":grinning face");
    let first = row_of(&text, "\u{1f600}");
    assert!(text[first].contains("grinning face") && !text[first].contains("U+"), "{text:#?}");
    assert!(text[first + 1].contains("emoji"), "{text:#?}");
}

#[test]
fn narrow_and_wide_symbols_keep_one_name_column() {
    let text = symbol_rows(&format!("{NOW}\t2\tsym:\u{2192}\n{NOW}\t1\tsym:\u{1f600}\n"), ":");
    let column = |name: &str| {
        let row = &text[row_of(&text, name)];
        text_width(&row[..row.find(name).unwrap_or(0)])
    };
    assert_eq!(column("rightwards arrow"), column("grinning face"), "{text:#?}");
}

/// A font check that counts its questions and finds missing the texts it was given.
struct Fake {
    missing: Vec<&'static str>,
    asked: usize,
}

impl GlyphCheck for Fake {
    fn has_glyphs(&mut self, text: &str) -> bool {
        self.asked += 1;
        !self.missing.contains(&text)
    }
}

/// `query` typed after `:`, drawn with `glyphs`.
fn symbol_view(query: &str, rows: u16, glyphs: &mut Fake) -> (Launcher, Boxed) {
    let mut l = Launcher::for_apps(LauncherConfig { rows, ..LauncherConfig::default() }, windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    let b = launcher_layout(232, 49, true);
    fit(&mut l, &b);
    type_text(&mut l, query);
    let boxed = render_with(&l, &b, glyphs);
    (l, boxed)
}

#[test]
fn a_missing_glyph_is_marked_and_shows_its_code_point() {
    let mut glyphs = Fake { missing: vec!["\u{1f600}"], asked: 0 };
    let (_, rows) = symbol_view(":grinning face", 10, &mut glyphs);
    let text = tool_text(&rows);
    let y = row_of(&text, "\u{1f600}");
    assert!(text[y].contains("U+1F600") && !text[y].contains('…'), "{text:#?}");
    let x = text[y].find("grinning face").unwrap();
    let styles: Vec<char> = rows.rows[y].styles().chars().collect();
    assert_eq!(styles[x], Style::MUTED.code(), "the name is dim: {}", rows.rows[y].styles());
    // A symbol the fonts have keeps its look and no code point.
    let (_, rows) = symbol_view(":grinning face", 10, &mut Fake { missing: vec![], asked: 0 });
    let text = tool_text(&rows);
    let y = row_of(&text, "\u{1f600}");
    assert!(!text[y].contains("U+"), "{text:#?}");
    assert_ne!(rows.rows[y].styles().chars().nth(x), Some(Style::MUTED.code()));
    // A variation selector or a skin tone is no second code point: a missing red heart is U+2764.
    let (_, rows) = symbol_view(":red heart", 10, &mut Fake { missing: vec!["\u{2764}\u{fe0f}"], asked: 0 });
    let text = tool_text(&rows);
    assert!(text.iter().any(|r| r.contains("red heart") && r.contains("U+2764") && !r.contains('…')), "{text:#?}");
    // A sequence shows its first code point, then an ellipsis.
    let (_, rows) = symbol_view(":woman technologist", 10, &mut Fake { missing: vec!["\u{1f469}\u{200d}\u{1f4bb}"], asked: 0 });
    let text = tool_text(&rows);
    assert!(text.iter().any(|r| r.contains("U+1F469 …")), "{text:#?}");
}

#[test]
fn only_visible_rows_are_checked() {
    let mut glyphs = Fake { missing: vec![], asked: 0 };
    // `rows` is far above what the pane holds: the page is what bounds the questions.
    let (l, _) = symbol_view(":a", 200, &mut glyphs);
    let page = page(&l, &launcher_layout(232, 49, true));
    assert!(l.results.len() > 3 * page, "many hits: {} for a page of {page}", l.results.len());
    assert!(glyphs.asked > 0 && glyphs.asked <= page, "asked {} times for a page of {page}", glyphs.asked);
}

#[test]
fn the_row_stays_selectable() {
    let mut glyphs = Fake { missing: vec!["\u{1f600}"], asked: 0 };
    let (mut l, _) = symbol_view(":grinning face", 10, &mut glyphs);
    assert_eq!(enter(&mut l), Outcome::Activate(Activation::Copy { text: "\u{1f600}".into(), record: Some("sym:\u{1f600}".into()) }));
}

/// `symbol_view` with a Nerd Font configured.
fn nerd_view(query: &str, glyphs: &mut Fake) -> Boxed {
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    l.nerd = true;
    l.set_catalog(catalog());
    let b = launcher_layout(232, 49, true);
    fit(&mut l, &b);
    type_text(&mut l, query);
    render_with(&l, &b, glyphs)
}

#[test]
fn a_nerd_row_shows_its_code_point_and_set() {
    let rows = nerd_view(":nf md heart", &mut Fake { missing: vec![], asked: 0 });
    let text = tool_text(&rows);
    let y = row_of(&text, "nf-md-heart");
    assert!(text[y].contains("U+F02D1 md"), "{text:#?}");
    assert!(text[y + 1].contains("nerd font"), "{text:#?}");
    let x = text[y].find("nf-md-heart").unwrap();
    assert_ne!(rows.rows[y].styles().chars().nth(x), Some(Style::MUTED.code()), "a drawn glyph is not dim");
}

#[test]
fn a_missing_nerd_glyph_is_dim_like_any_other() {
    let rows = nerd_view(":nf md heart", &mut Fake { missing: vec!["\u{f02d1}"], asked: 0 });
    let text = tool_text(&rows);
    let y = row_of(&text, "nf-md-heart");
    assert!(text[y].contains("U+F02D1 md") && !text[y].contains('…'), "{text:#?}");
    let x = text[y].find("nf-md-heart").unwrap();
    assert_eq!(rows.rows[y].styles().chars().nth(x), Some(Style::MUTED.code()), "{}", rows.rows[y].styles());
}

#[test]
fn files_mode_says_scanning_then_no_recent_files() {
    let mut l = Launcher::for_apps(LauncherConfig::default(), vec![], History::empty(200), NOW);
    l.key(Key::Char('~'));
    assert_eq!(l.mode, Mode::Files);
    assert_eq!(empty(&l), "scanning…", "before the catalog arrives");
    l.set_catalog(catalog());
    assert_eq!(empty(&l), "scanning…", "the apps are there, the files are a delivery of their own");
    l.set_recent(vec![]);
    assert_eq!(empty(&l), "no recent files · GTK apps list them", "the delivery holds none");
    l.key(Key::Char('x'));
    assert_eq!(empty(&l), "no match");
}

/// Whether any drawn row of `l` holds `needle`.
fn draws(l: &Launcher, b: &BoxLayout, needle: &str) -> bool {
    tool_text(&draw_in(l, b)).iter().any(|r| r.contains(needle))
}

#[test]
fn the_empty_all_field_lists_the_working_prefixes() {
    let (mut l, b) = panel_launcher();
    let all = "? web · : symbols · / tools · ~ files · $ shell · > commands · 2+2 maths";
    assert!(draws(&l, &b, all), "{:#?}", tool_text(&draw_in(&l, &b)));
    assert!(!draws(&l, &b, "clipboard"), "the clipboard history is off by default");
    type_text(&mut l, "x");
    assert!(!draws(&l, &b, "? web"), "the first key takes the placeholder away");
}

#[test]
fn a_prefix_that_is_off_is_left_out() {
    let mut config = LauncherConfig { search: String::new(), ..LauncherConfig::default() };
    config.prefixes.tools = String::new();
    config.files.recent_files = 0;
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    let (l, b) = in_panel(l);
    assert!(draws(&l, &b, ": symbols · $ shell · > commands · 2+2 maths"), "{:#?}", tool_text(&draw_in(&l, &b)));
    for gone in ["? web", "/ tools", "~ files"] {
        assert!(!draws(&l, &b, gone), "{gone} is off");
    }

    let (mut l, b) = panel_launcher();
    l.clipboard = Some(Clip::Ready);
    assert!(draws(&l, &b, "$ shell · \" clipboard · > commands"));
    assert!(!draws(&l, &b, "; snippets"), "no snippets loaded");
    l.set_snippets(vec![alpheus_config::launcher::snippets::Snippet { name: "ISO date".into(), key: "iso".into(), text: "{date}".into() }]);
    // Every prefix is on here, so the row is full and drops its last hint ("2+2 maths").
    assert!(draws(&l, &b, "> commands · ; snippets"), "{:#?}", tool_text(&draw_in(&l, &b)));

    let mut config = LauncherConfig::default();
    config.prefixes.files = "@".into();
    config.prefixes.commands = "!".into();
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    let (l, b) = in_panel(l);
    assert!(draws(&l, &b, "@ files"), "a configured prefix shows as configured");
    assert!(draws(&l, &b, "! commands"));
}

#[test]
fn a_search_shortcut_names_itself_in_the_row_and_shows_its_url_in_the_card() {
    let mut config = LauncherConfig::default();
    config.search_shortcuts.insert("docs".into(), "https://docs.example.org/?q={query}".into());
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    let (mut l, b) = in_panel(l);
    type_text(&mut l, "?docs serde");
    assert!(draws(&l, &b, "Search docs: serde"), "{:#?}", tool_text(&draw_in(&l, &b)));
    assert!(draws(&l, &b, "https://docs.example.org/?q=serde"), "{:#?}", tool_text(&draw_in(&l, &b)));
}

#[test]
fn only_the_all_mode_lists_prefixes() {
    let (mut l, b) = panel_launcher();
    l.key(Key::Tab);
    assert!(!draws(&l, &b, "? web"), "another tab");
    let (l, b) = in_panel(Launcher::for_calc(LauncherConfig::default()));
    assert!(!draws(&l, &b, "? web"), "the calculator");
    let (l, b) = in_panel(Launcher::for_windows(LauncherConfig::default(), windows()));
    assert!(!draws(&l, &b, "? web"), "the switcher");
    let (l, b) = in_panel(Launcher::for_dmenu(LauncherConfig::default(), None, vec!["a".into()], DmenuFlags::default()));
    assert!(!draws(&l, &b, "? web"), "a script menu");
    let flags = DmenuFlags { password: true, ..DmenuFlags::default() };
    let (l, b) = in_panel(Launcher::for_dmenu(LauncherConfig::default(), None, vec![], flags));
    assert!(!draws(&l, &b, "? web"), "a password prompt");
}

#[test]
fn the_narrowest_box_cuts_the_prefixes_after_a_whole_item() {
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    let b = launcher_layout(62, 49, l.has_modes());
    fit(&mut l, &b);
    let text = tool_text(&draw_in(&l, &b));
    let row = text.iter().find(|r| r.contains("? web")).unwrap_or_else(|| panic!("{text:#?}"));
    let shown = row[row.find("? web").unwrap()..].trim_end_matches(|c: char| !c.is_alphanumeric());
    let items = ["web", "symbols", "tools", "files", "shell", "commands", "maths"];
    assert!(items.iter().any(|i| shown.ends_with(i)), "cut mid-item: {shown:?}");
    assert!(!shown.ends_with("maths"), "60 columns cannot hold every item: {shown:?}");
}

/// `"` alone while the history is not available says so, instead of `no match`.
#[test]
fn a_bare_quote_says_the_clipboard_history_is_off() {
    for (state, words) in [
        (Some(Clip::Off), "the clipboard history is off · Settings"),
        (Some(Clip::NoProtocol), "no clipboard protocol"),
        (None, "no match"),
    ] {
        let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
        l.set_catalog(Catalog::default());
        l.clipboard = state;
        let b = launcher_layout(232, 49, true);
        fit(&mut l, &b);
        type_text(&mut l, "\"");
        let text = tool_text(&draw_in(&l, &b)).join("\n");
        assert!(text.contains(words), "{words}: {text}");
    }
}

/// A dim tool found in Mod+Space: its card says why and offers `Open` only when it has a place.
#[test]
fn a_dim_tools_card_offers_open_only_with_a_place() {
    use crate::tools::catalog::Catalog as Tools;
    use crate::tools::catalog::context::Context;
    use crate::tools::catalog::program::Program;
    let c = Context { captures: true, ocr: Program::Missing("tesseract"), ..Context::default() };
    for (query, open) in [("ocr", false), ("wallpaper", true)] {
        let config = LauncherConfig::default();
        let tools = Tools::build(&config.tools, &c, &mut |_| {});
        let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
        l.set_catalog(Catalog::default());
        l.set_tools(tools);
        let (mut l, b) = in_panel(l);
        type_text(&mut l, query);
        let card = card_text(&l, &b);
        assert_eq!(card.iter().any(|r| r.contains("Open")), open, "{query}: {card:#?}");
    }
}

#[test]
fn a_snippet_row_draws_its_key_preview_and_card() {
    use alpheus_common::exec::argv::Argv;
    use alpheus_config::launcher::snippets::Snippet;
    let config = LauncherConfig { type_argv: Some(Argv::fixed(&["wtype", "-"])), ..LauncherConfig::default() };
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    l.set_snippets(vec![Snippet { name: "Greeting".into(), key: "hi".into(), text: "Hello,\nWorld!".into() }]);
    let (mut l, b) = in_panel(l);
    type_text(&mut l, ";hi");
    let text = tool_text(&draw_in(&l, &b)).join("\n");
    assert!(text.contains("Greeting"), "{text}");
    assert!(text.contains(";hi · Hello,"), "{text}");
    assert!(text.contains("World!"), "{text}");
    assert!(text.contains("Copy"), "{text}");
    assert!(text.contains("Type"), "{text}");
}
