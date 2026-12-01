//! The launcher's modes drawn as the command panel, on anonymised fixtures.

use super::*;
use crate::compositor::Toplevel;
use crate::keys::Key;
use crate::launcher::config::LauncherConfig;
use crate::launcher::desktop::DesktopAction;
use crate::launcher::history::History;
use crate::launcher::matching::Mode;
use crate::launcher::scan::Catalog;
use crate::launcher::view::panel::pane_lines;
use crate::launcher::view::tests::{NOW, app, draw_in, snapshot_with_shapes, tool_text};
use crate::launcher::view::{BoxLayout, Click, hit, panel_room, tools_layout};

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
    let (columns, rows) = panel_room(232, 49);
    let b = tools_layout(232, 49, (columns, rows));
    l.set_list_rows(pane_lines(&b) / 2);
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
