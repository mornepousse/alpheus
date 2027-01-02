//! Ctrl+K on an app, a window or a clipboard row: what the list holds and what each line asks for.

use super::launcher::{catalog, launcher, typed, windows};
use crate::files::action_row::row_actions;
use crate::matching::source::Source;
use crate::state::activation::Activation;
use crate::state::clip_act::ClipAct;
use crate::state::launcher::*;
use alpheus_launcher_kit::clipboard::history::clip_row::ClipRow;

fn labels(l: &Launcher, source: Source) -> Vec<(String, String)> {
    row_actions(l, source).iter().map(|r| (r.label.to_string(), r.keys.join(" "))).collect()
}

fn pair(label: &str, keys: &str) -> (String, String) {
    (label.into(), keys.into())
}

fn clip(first: &str, more_lines: usize) -> ClipRow {
    ClipRow { id: 7, preview: first.into(), first: first.into(), more_lines, line_break: more_lines > 0, pinned: false }
}

fn on_clip(config: &str, row: ClipRow) -> Launcher {
    Launcher::for_clipboard(LauncherConfig::from_text(config).unwrap(), vec![row])
}

/// Down the list of the selected row to `label`, then Enter.
fn pick(l: &mut Launcher, label: &str) -> Outcome {
    assert_eq!(l.key(Key::CtrlK), Outcome::Redraw);
    let source = l.action_list.as_ref().expect("the list is open").source;
    let at = row_actions(l, source).iter().position(|r| r.label == label).unwrap_or_else(|| panic!("no line {label}"));
    for _ in 0..at {
        l.key(Key::Down);
    }
    l.key(Key::Enter)
}

#[test]
fn an_app_lists_open_its_desktop_actions_the_terminal_and_the_command() {
    let mut l = launcher();
    typed(&mut l, "firefox");
    let source = l.selected_hit().unwrap().source;
    assert_eq!(
        labels(&l, source),
        [
            pair("Open", "⏎"),
            pair("New Window", "Ctrl ⏎"),
            pair("New Private Window", ""),
            pair("Open in terminal", ""),
            pair("Copy command", ""),
        ]
    );
    assert_eq!(pick(&mut l, "New Private Window"), Outcome::Activate(Activation::App { index: 0, action: Some(1) }));
    assert_eq!(pick(&mut l, "Open"), Outcome::Activate(Activation::App { index: 0, action: None }));
    assert_eq!(pick(&mut l, "Open in terminal"), Outcome::Activate(Activation::AppTerminal { index: 0 }));
    assert_eq!(pick(&mut l, "Copy command"), Outcome::Activate(Activation::Copy { text: "firefox".into(), record: None }));
}

#[test]
fn a_terminal_app_has_no_terminal_line_and_no_copy_program_no_copy_line() {
    let config = LauncherConfig::from_text("copy = []").unwrap();
    let mut l = Launcher::for_apps(config, vec![], History::empty(200), 1_800_000_000);
    let mut apps = catalog();
    apps.apps.truncate(1);
    apps.apps[0].terminal = true;
    apps.apps[0].actions.clear();
    l.set_catalog(apps);
    assert_eq!(labels(&l, Source::App(0)), [pair("Open", "⏎")]);
}

#[test]
fn a_window_lists_focus_and_the_two_copies() {
    let mut l = launcher();
    typed(&mut l, "mail");
    let source = l.selected_hit().unwrap().source;
    assert_eq!(source, Source::Window(1));
    assert_eq!(labels(&l, source), [pair("Focus", "⏎"), pair("Copy class", ""), pair("Copy title", "")]);
    assert_eq!(pick(&mut l, "Copy class"), Outcome::Activate(Activation::Copy { text: "firefox".into(), record: None }));
    assert_eq!(pick(&mut l, "Copy title"), Outcome::Activate(Activation::Copy { text: "Mail".into(), record: None }));
    assert_eq!(pick(&mut l, "Focus"), Outcome::Activate(Activation::Window(1)));

    let mut titleless = windows();
    titleless[0].title.clear();
    let l = Launcher::for_apps(LauncherConfig::default(), titleless, History::empty(200), 1_800_000_000);
    assert_eq!(labels(&l, Source::Window(0)), [pair("Focus", "⏎"), pair("Copy class", "")], "nothing to copy of an empty title");
}

#[test]
fn the_keys_of_an_app_row_are_the_same_with_the_list_closed() {
    let mut l = launcher();
    typed(&mut l, "firefox");
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Activate(Activation::App { index: 0, action: Some(0) }));
    assert_eq!(l.key(Key::Right), Outcome::Redraw, "the card's picker still steps");
    assert_eq!(l.key(Key::Enter), Outcome::Activate(Activation::App { index: 0, action: Some(0) }));
}

#[test]
fn a_clipboard_line_that_is_one_word_of_text_lists_copy_and_notes() {
    let l = on_clip("", clip("hello", 0));
    assert_eq!(labels(&l, Source::Clip(0)), [pair("Copy", "⏎"), pair("Send to Notes", "")]);
}

#[test]
fn a_clipboard_row_offers_what_its_text_allows() {
    let typing = "type = [\"typer\", \"-\"]";
    let l = on_clip(typing, clip("first", 2));
    assert_eq!(labels(&l, Source::Clip(0)), [pair("Copy", "⏎"), pair("Copy as one line", ""), pair("Send to Notes", "")]);
    let l = on_clip(typing, clip("ls", 0));
    assert_eq!(labels(&l, Source::Clip(0)), [pair("Copy", "⏎"), pair("Type", "Shift ⏎"), pair("Send to Notes", "")]);
    for (text, extra) in [
        ("https://example.org/a?b=1", "Open URL"),
        ("http://example.org", "Open URL"),
        ("/srv/data/report", "Open folder"),
        ("~/projects", "Open folder"),
    ] {
        let l = on_clip("", clip(text, 0));
        let got: Vec<String> = labels(&l, Source::Clip(0)).into_iter().map(|r| r.0).collect();
        assert_eq!(got, ["Copy", extra, "Send to Notes"], "{text}");
    }
    for text in ["https://example.org and more", "ftp://example.org", "projects/x", "~user/x"] {
        let l = on_clip("", clip(text, 0));
        assert_eq!(labels(&l, Source::Clip(0)).len(), 2, "{text}");
    }
    // A URL or a path with more lines under it is a text, not an address.
    let l = on_clip("", clip("https://example.org", 1));
    assert!(!labels(&l, Source::Clip(0)).iter().any(|r| r.0 == "Open URL"));
    // No program, no line.
    let l = on_clip("open = []\ncopy = []", clip("https://example.org", 3));
    assert_eq!(labels(&l, Source::Clip(0)).len(), 2);
}

#[test]
fn the_clipboard_lines_ask_the_daemon_by_id() {
    let run = |act| Outcome::Activate(Activation::ClipRun { id: 7, act });
    let config = "type = [\"typer\", \"-\"]";
    let mut l = on_clip(config, clip("first", 2));
    assert_eq!(pick(&mut l, "Copy as one line"), run(ClipAct::CopyLine));
    let mut l = on_clip(config, clip("ls", 0));
    assert_eq!(pick(&mut l, "Type"), run(ClipAct::Type));
    assert_eq!(l.key(Key::ShiftEnter), run(ClipAct::Type), "Shift+Enter types without the list");
    // A line break typed into a terminal is an Enter: such an entry is copied, never typed. A
    // trailing one counts, though no line shows for it.
    let mut trailing = clip("ls", 0);
    trailing.line_break = true;
    for row in [clip("first", 2), trailing] {
        let mut l = on_clip(config, row);
        assert!(!labels(&l, Source::Clip(0)).iter().any(|r| r.0 == "Type"));
        assert_eq!(l.key(Key::ShiftEnter), Outcome::Activate(Activation::Clip { id: 7 }));
    }
    let mut l = on_clip("", clip("https://example.org", 0));
    assert_eq!(pick(&mut l, "Open URL"), run(ClipAct::OpenUrl));
    let mut l = on_clip("", clip("/srv/data", 0));
    assert_eq!(pick(&mut l, "Open folder"), run(ClipAct::OpenFolder));
}

#[test]
fn shift_enter_on_a_clipboard_row_without_type_stays_enter_and_ctrl_enter_the_pin() {
    let mut l = on_clip("", clip("hello", 0));
    assert_eq!(l.key(Key::ShiftEnter), Outcome::Activate(Activation::Clip { id: 7 }));
    assert!(matches!(l.key(Key::CtrlEnter), Outcome::Edit(_)));
}
