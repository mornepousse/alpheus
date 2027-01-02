use super::launcher::{catalog, launcher, typed};
use crate::state::launcher::*;
use crate::testing::file;
use alpheus_launcher_kit::files::recent_file::RecentFile;
use std::path::PathBuf;

fn files_launcher(files: Vec<RecentFile>) -> Launcher {
    let mut l = launcher();
    l.set_recent(files);
    l
}

fn off() -> Launcher {
    let config = LauncherConfig::from_text("recent_files = 0").unwrap();
    let mut l = Launcher::for_apps(config, vec![], History::empty(200), 1_800_000_000);
    l.set_catalog(catalog());
    l
}

fn paths(l: &Launcher) -> Vec<&str> {
    let files = l.recent.as_deref().unwrap_or(&[]);
    l.results
        .iter()
        .filter_map(|h| match h.source {
            Source::File(i) => files.get(i).map(|f| f.path.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn tab_reaches_files_only_when_on() {
    let mut l = files_launcher(vec![]);
    for _ in 0..4 {
        l.key(Key::Tab);
    }
    assert_eq!(l.mode, Mode::Files);
    l.key(Key::Tab);
    assert_eq!(l.mode, Mode::All, "wraps");
    l.key(Key::BackTab);
    assert_eq!(l.mode, Mode::Files);

    let mut l = files_launcher(vec![]);
    typed(&mut l, "~");
    assert_eq!((l.mode, l.query.as_str()), (Mode::Files, ""));
    l.key(Key::Backspace);
    assert_eq!(l.mode, Mode::All, "Backspace on the empty query goes back");

    let mut l = off();
    for _ in 0..4 {
        l.key(Key::Tab);
    }
    assert_eq!(l.mode, Mode::All, "no Files tab with recent_files = 0");
    typed(&mut l, "~");
    assert_eq!((l.mode, l.query.as_str()), (Mode::All, "~"), "`~` stays text");
}

#[test]
fn files_mode_lists_and_ranks() {
    let mut l = files_launcher(vec![
        file("/home/user/Documents/report.pdf", false),
        file("/home/user/notes.txt", false),
        file("/home/user/reports", true),
    ]);
    typed(&mut l, "~");
    assert_eq!(paths(&l), ["/home/user/Documents/report.pdf", "/home/user/notes.txt", "/home/user/reports"]);
    typed(&mut l, "rep");
    let mut got = paths(&l);
    got.sort_unstable();
    assert_eq!(got, ["/home/user/Documents/report.pdf", "/home/user/reports"]);
    assert_eq!(l.results.len(), 2, "only files in this mode");
}

#[test]
fn a_selection_survives_a_reordering_catalog() {
    let mut l = files_launcher(vec![file("/home/user/a.txt", false), file("/home/user/notes.txt", false), file("/home/user/b.txt", false)]);
    typed(&mut l, "~");
    l.key(Key::Down);
    let at = |l: &Launcher| match l.selected_hit().map(|h| h.source) {
        Some(Source::File(i)) => l.recent.as_ref().and_then(|r| r.get(i)).map(|f| f.path.clone()),
        _ => None,
    };
    assert_eq!(at(&l).as_deref(), Some("/home/user/notes.txt"));
    l.set_recent(vec![file("/home/user/b.txt", false), file("/home/user/a.txt", false), file("/home/user/notes.txt", false)]);
    assert_eq!(at(&l).as_deref(), Some("/home/user/notes.txt"), "kept by identity, not by index");
}

#[test]
fn files_never_reach_other_origins() {
    let config = || LauncherConfig::default();
    assert!(config().files.on());
    let others = [
        Launcher::for_script(config(), None, vec!["x".into()]),
        Launcher::for_calc(config()),
        Launcher::for_clipboard(config(), vec![]),
        Launcher::for_windows(config(), vec![]),
    ];
    for mut l in others {
        assert!(!l.files_on(), "{:?}", l.mode);
        assert_eq!(l.cycle(), &Mode::CYCLE[..4]);
        typed(&mut l, "~");
        assert_ne!(l.mode, Mode::Files);
        l.key(Key::Tab);
        assert_ne!(l.mode, Mode::Files);
    }
    assert!(launcher().files_on());
}

fn all_with_files(config: LauncherConfig, files: Vec<RecentFile>) -> Launcher {
    let mut l = Launcher::for_apps(config, vec![], History::empty(200), 1_800_000_000);
    l.set_catalog(catalog());
    l.set_recent(files);
    l
}

fn has_file(l: &Launcher) -> bool {
    l.results.iter().any(|h| matches!(h.source, Source::File(_)))
}

#[test]
fn files_join_the_all_list_by_name_prefix_only() {
    let files = vec![file("/home/user/Documents/report.pdf", false), file("/home/user/oldfish.txt", false)];
    let mut l = all_with_files(LauncherConfig::default(), files);
    assert!(!has_file(&l), "an empty query");
    typed(&mut l, "re");
    assert_eq!(paths(&l), ["/home/user/Documents/report.pdf"]);
    l.key(Key::CtrlU);
    typed(&mut l, "ish");
    assert!(!has_file(&l), "`ish` is inside `oldfish`, not a prefix of a word: fuzzy alone never lists a file");
    l.key(Key::CtrlU);
    typed(&mut l, "fi");
    assert!(!paths(&l).contains(&"/home/user/oldfish.txt"));
}

#[test]
fn no_file_on_a_one_character_or_prefixed_query() {
    let files = vec![file("/home/user/report.pdf", false)];
    for q in ["r", "?re", ":re", "$re", "\"re"] {
        let mut l = all_with_files(LauncherConfig::default(), files.clone());
        typed(&mut l, q);
        assert!(!has_file(&l), "{q:?}");
    }
    let mut l = all_with_files(LauncherConfig::default(), files);
    typed(&mut l, "re");
    assert!(has_file(&l));
}

#[test]
fn recent_files_zero_shows_no_file_row() {
    let config = LauncherConfig::from_text("recent_files = 0").unwrap();
    let mut l = all_with_files(config, vec![file("/home/user/report.pdf", false)]);
    typed(&mut l, "re");
    assert!(!has_file(&l));
}

#[test]
fn files_stay_out_of_the_other_modes() {
    let mut l = all_with_files(LauncherConfig::default(), vec![file("/home/user/report.pdf", false)]);
    l.key(Key::Tab);
    typed(&mut l, "re");
    assert_eq!(l.mode, Mode::Apps);
    assert!(!has_file(&l));
}

fn on_a_file(extra: &str) -> Launcher {
    let mut l = crate::files::tests::action_row::launcher(extra);
    l.key(Key::Char('~'));
    assert_eq!(l.mode, Mode::Files);
    l
}

fn action(o: Outcome) -> Option<FileAction> {
    match o {
        Outcome::Activate(Activation::File { index: 0, action }) => Some(action),
        _ => None,
    }
}

#[test]
fn the_keys_of_a_file_row_run_its_actions() {
    let extra = "[[file_actions]]\nname = \"Print\"\nrun = [\"print-it\", \"{path}\"]\n";
    let mut l = on_a_file(extra);
    assert_eq!(action(l.key(Key::Enter)), Some(FileAction::Open));
    assert_eq!(action(l.key(Key::CtrlEnter)), Some(FileAction::OpenFolder));
    assert_eq!(action(l.key(Key::CtrlC)), Some(FileAction::CopyPath));
    assert_eq!(action(l.key(Key::CtrlShiftC)), Some(FileAction::CopyName));
    assert_eq!(action(l.key(Key::Alt(1))), Some(FileAction::User(0)));
    assert_eq!(l.key(Key::Alt(2)), Outcome::Nothing, "only one action is configured");
    l.config.open = None;
    assert_eq!(l.key(Key::Enter), Outcome::Nothing, "no opener: nothing to open with");
}

#[test]
fn a_missing_file_says_it_is_gone() {
    let mut l = on_a_file("");
    if let Some(f) = l.recent.as_mut().and_then(|r| r.get_mut(0)) {
        f.missing = true;
    }
    for k in [Key::Enter, Key::CtrlEnter] {
        assert_eq!(l.key(k), Outcome::Redraw, "{k:?}");
        assert_eq!(l.message.as_deref(), Some("the file is gone"));
    }
    assert_eq!(action(l.key(Key::CtrlC)), Some(FileAction::CopyPath), "its path can still be copied");
}

#[test]
fn the_other_rows_keep_their_keys() {
    let mut l = launcher();
    assert_eq!(l.key(Key::Alt(1)), Outcome::Nothing);
    assert!(matches!(l.key(Key::Enter), Outcome::Activate(Activation::App { .. })));
}

#[test]
fn ctrl_k_opens_picks_runs_and_closes() {
    let mut l = on_a_file("");
    assert!(l.action_list.is_none());
    assert_eq!(l.key(Key::CtrlK), Outcome::Redraw);
    assert_eq!(l.action_list.as_ref().map(|a| a.picked), Some(0));
    assert_eq!(l.key(Key::Up), Outcome::Nothing, "no wrap above the first action");
    assert_eq!(l.key(Key::Down), Outcome::Redraw);
    assert_eq!(action(l.key(Key::Enter)), Some(FileAction::OpenFolder), "Down picked the second action");
    assert!(l.action_list.is_none(), "running closes the list");

    // Esc and Ctrl+K close it and keep the query.
    let before = l.query.clone();
    for close in [Key::Escape, Key::CtrlK] {
        l.key(Key::CtrlK);
        assert_eq!(l.key(close), Outcome::Redraw, "{close:?}");
        assert!(l.action_list.is_none());
        assert_eq!(l.query, before);
    }

    // Typing is swallowed while it is open; Ctrl+N and Ctrl+P pick like the arrows.
    l.key(Key::CtrlK);
    assert_eq!(l.key(Key::Char('x')), Outcome::Nothing);
    assert_eq!(l.query, before, "a typed character does not reach the query");
    l.key(Key::CtrlN);
    l.key(Key::CtrlN);
    assert_eq!(l.action_list.as_ref().map(|a| a.picked), Some(2));
    l.key(Key::CtrlP);
    assert_eq!(l.action_list.as_ref().map(|a| a.picked), Some(1));
    for _ in 0..9 {
        l.key(Key::Down);
    }
    assert_eq!(l.action_list.as_ref().map(|a| a.picked), Some(4), "no wrap below the last action");
    // A row's own shortcut runs its action from inside the list.
    assert_eq!(action(l.key(Key::CtrlC)), Some(FileAction::CopyPath));
    assert!(l.action_list.is_none());
    // A new ranking closes it.
    l.key(Key::CtrlK);
    l.key(Key::Escape);
    l.key(Key::CtrlK);
    l.set_recent(vec![]);
    assert!(l.action_list.is_none(), "a refilter closes the list");
}

#[test]
fn ctrl_k_on_other_rows_does_nothing() {
    // A calculator's answer has no list (apps and windows have one: tests/actions.rs).
    let mut l = launcher();
    typed(&mut l, "2+2");
    assert_eq!(l.key(Key::CtrlK), Outcome::Nothing);
    assert!(l.action_list.is_none());
}

fn on_a_symbol(extra: &str) -> Launcher {
    let config = LauncherConfig::from_text(&format!("copy = [\"clip-it\"]\n{extra}")).unwrap();
    let mut l = Launcher::for_apps(config, vec![], History::empty(200), 1_800_000_000);
    for c in ":euro sign".chars() {
        l.key(Key::Char(c));
    }
    l
}

#[test]
fn the_symbol_list_copies_names_and_types() {
    let mut l = on_a_symbol("type = [\"typer\", \"-\"]");
    assert_eq!(l.key(Key::CtrlK), Outcome::Redraw);
    assert!(matches!(l.key(Key::Enter), Outcome::Activate(Activation::Copy { ref text, .. }) if text == "\u{20ac}"));
    l.key(Key::CtrlK);
    l.key(Key::Down);
    assert!(matches!(l.key(Key::Enter), Outcome::Activate(Activation::Copy { ref text, .. }) if text.to_lowercase().contains("euro")));
    l.key(Key::CtrlK);
    l.key(Key::Down);
    l.key(Key::Down);
    assert!(matches!(l.key(Key::Enter), Outcome::Activate(Activation::Type { .. })));
    // Without `type` there is no third action to pick.
    let mut l = on_a_symbol("");
    l.key(Key::CtrlK);
    for _ in 0..5 {
        l.key(Key::Down);
    }
    assert_eq!(l.action_list.as_ref().map(|a| a.picked), Some(1));
}

#[test]
fn ctrl_r_is_inert_outside_the_five_tabs() {
    for mode in [Mode::Tools, Mode::Processes, Mode::Calc, Mode::Clipboard, Mode::Script] {
        let mut l = launcher();
        l.queries_path = Some(PathBuf::from("/nowhere/launcher-queries"));
        l.mode = mode;
        assert_eq!(l.key(Key::CtrlR), Outcome::Nothing, "{mode:?}");
        assert!(l.recall.is_none() && l.message.is_none(), "{mode:?}");
    }
    let mut l = launcher();
    l.queries_path = Some(PathBuf::from("/nowhere/launcher-queries"));
    l.mode = Mode::Files;
    assert_eq!(l.key(Key::CtrlR), Outcome::Recall, "a kept tab");
}

fn recalling(rows: &[&str]) -> Launcher {
    let mut l = launcher();
    l.queries_path = Some(PathBuf::from("/nowhere/launcher-queries"));
    assert_eq!(l.key(Key::CtrlR), Outcome::Recall);
    l.open_recall(rows.iter().map(|r| r.to_string()).collect());
    l
}

#[test]
fn ctrl_r_off_says_so() {
    let mut l = launcher();
    assert!(l.queries_path.is_none());
    assert_eq!(l.key(Key::CtrlR), Outcome::Redraw);
    assert_eq!(l.message.as_deref(), Some("search history is off"));
    assert!(l.recall.is_none());
    // A menu that never keeps a search says nothing: Ctrl+R stays inert there.
    let mut s = Launcher::for_script(LauncherConfig::default(), None, vec!["a".into()]);
    assert_eq!(s.key(Key::CtrlR), Outcome::Nothing);
    assert!(s.message.is_none());
}

#[test]
fn ctrl_r_fill_delete_back() {
    let mut l = recalling(&["firefox", "report"]);
    typed(&mut l, "rep");
    assert_eq!(l.query, "", "typing filters the sheet, the query waits");
    assert_eq!(l.recall.as_ref().unwrap().shown(), ["report"]);
    assert_eq!(l.key(Key::Enter), Outcome::Redraw, "runs nothing");
    assert_eq!(l.query, "report");
    assert_eq!(l.mode, Mode::All);
    assert_eq!(l.key(Key::Char('s')), Outcome::Redraw);
    l.key(Key::Backspace);
    let mut r = recalling(&["firefox"]);
    r.key(Key::Enter);
    assert!(r.results.iter().any(|h| matches!(h.source, Source::App(_))), "refiltered on the query");
    let mut r = recalling(&["zzzz-no-such-app"]);
    r.key(Key::Enter);
    assert!(r.results.iter().all(|h| !matches!(h.source, Source::App(_))), "the list follows the new query");
    assert!(l.recall.is_none());

    let mut l = recalling(&["firefox", "report"]);
    typed(&mut l, "REP");
    assert_eq!(l.key(Key::Delete), Outcome::ForgetQuery("report".into()));
    assert!(l.recall.as_ref().unwrap().shown().is_empty());
    assert_eq!(l.key(Key::Enter), Outcome::Nothing, "nothing to pick");
    assert!(l.recall.is_some());

    let mut l = recalling(&["firefox"]);
    typed(&mut l, "fi");
    l.key(Key::Backspace);
    l.key(Key::Backspace);
    typed(&mut l, "x");
    assert_eq!(l.query, "");
    assert_eq!(l.key(Key::Escape), Outcome::Redraw, "Esc goes back, never closes");
    assert!(l.recall.is_none());
    assert_eq!(l.query, "", "the query before is kept as it was");

    let mut l = launcher();
    typed(&mut l, "fire");
    l.queries_path = Some(PathBuf::from("/nowhere/launcher-queries"));
    l.key(Key::CtrlR);
    l.open_recall(vec!["other".into()]);
    assert_eq!(l.key(Key::CtrlR), Outcome::Redraw);
    assert!(l.recall.is_none());
    assert_eq!(l.query, "fire");
    assert_eq!(l.key(Key::Escape), Outcome::Close, "Esc closes again once back");
}

fn kept_when_typed(l: &mut Launcher, q: &str) -> bool {
    l.query = q.to_string();
    l.keeps_query(&Activation::App { index: 0, action: None })
}

#[test]
fn a_query_starting_with_a_prefix_character_is_never_recorded() {
    let mut l = launcher();
    l.queries_path = Some(PathBuf::from("/nowhere/launcher-queries"));
    assert!(kept_when_typed(&mut l, "fire"));
    assert!(kept_when_typed(&mut l, "wezterm"), "`w ` is the windows prefix, `wezterm` is not");
    // Built in, switched on or not (`?` and `"` are off in this launcher).
    for q in ["?cats", "/x", "~x", ":x", "$x", "\"x", "=1+1", ">x", "w x"] {
        assert!(!kept_when_typed(&mut l, q), "{q}");
    }
    // Configured: the user's own, whatever it is.
    let config = LauncherConfig::from_text("[prefixes]\ncommands = \"!\"\nwindows = \"@@\"\ntools = \"%\"\nfiles = \"^\"").unwrap();
    let mut l = Launcher::for_apps(config, vec![], History::empty(200), 1_800_000_000);
    l.queries_path = Some(PathBuf::from("/nowhere/launcher-queries"));
    for q in ["!x", "@@x", "%x", "^x"] {
        assert!(!kept_when_typed(&mut l, q), "{q}");
    }
    assert!(kept_when_typed(&mut l, "@x"));
}

#[test]
fn a_click_on_the_current_tab_closes_the_sheet() {
    let mut l = recalling(&["one"]);
    let tab = l.mode;
    assert_eq!(l.click_mode(tab), Outcome::Redraw);
    assert!(l.recall.is_none());
    assert_eq!(l.click_mode(tab), Outcome::Nothing, "no sheet, nothing to do");
}

#[test]
fn the_recall_filter_stops_at_256_bytes() {
    let mut l = recalling(&["one"]);
    for _ in 0..300 {
        l.key(Key::Char('a'));
    }
    assert_eq!(l.recall.as_ref().unwrap().filter.len(), 256);
    // A wide character that would cross the cap is refused whole, not cut.
    let mut l = recalling(&["one"]);
    for _ in 0..255 {
        l.key(Key::Char('a'));
    }
    l.key(Key::Char('é'));
    assert_eq!(l.recall.as_ref().unwrap().filter.len(), 255);
    l.key(Key::Backspace);
    l.key(Key::Char('b'));
    assert_eq!(l.recall.as_ref().unwrap().filter.len(), 255, "Backspace frees room");
}

#[test]
fn a_held_delete_forgets_one_query_only() {
    let mut l = recalling(&["one", "two", "three"]);
    assert_eq!(l.key_repeat(Key::Delete, true), Outcome::Nothing, "an auto-repeat forgets nothing");
    assert_eq!(l.recall.as_ref().unwrap().shown(), ["one", "two", "three"]);
    assert_eq!(l.key_repeat(Key::Delete, false), Outcome::ForgetQuery("one".into()), "a fresh press does");
    assert_eq!(l.key_repeat(Key::Delete, true), Outcome::Nothing, "then the hold stops there");
    assert_eq!(l.recall.as_ref().unwrap().shown(), ["two", "three"]);
}

#[test]
fn recall_moves_and_clicks() {
    let mut l = recalling(&["one", "two", "three"]);
    l.key(Key::Down);
    l.key(Key::Down);
    l.key(Key::Down);
    assert_eq!(l.recall.as_ref().unwrap().selected, 2, "clamped");
    l.key(Key::Up);
    assert_eq!(l.click(0, false), Outcome::Redraw);
    assert_eq!(l.query, "one", "a click picks the row as Enter does");
}

/// A click on a row of the open action list runs that action, past the last result too: the list has
/// more lines than the search has results (one file, four actions).
#[test]
fn a_left_click_on_an_action_row_runs_it_and_a_right_one_does_nothing() {
    let mut l = on_a_file("");
    assert_eq!(l.results.len(), 1);
    l.key(Key::CtrlK);
    assert_eq!(action(l.click(3, false)), Some(FileAction::CopyName));
    assert!(l.action_list.is_none());
    l.key(Key::CtrlK);
    assert_eq!(l.click(1, true), Outcome::Nothing, "a right click runs nothing");
    assert!(l.action_list.is_some(), "and the list stays open");
    assert_eq!(action(l.click(1, false)), Some(FileAction::OpenFolder));
    l.key(Key::CtrlK);
    assert_eq!(l.click(9, false), Outcome::Redraw, "below the last action: the list closes, nothing runs");
    assert!(l.action_list.is_none());
}

#[test]
fn ctrl_space_on_an_app_row_does_nothing() {
    let mut l = launcher();
    assert!(matches!(l.selected_hit().map(|h| h.source), Some(Source::App(_))));
    assert_eq!(l.key(Key::CtrlSpace), Outcome::Nothing);
    assert!(l.preview.is_none() && l.preview_wants().is_none());
}
