use super::super::tests::{catalog, launcher, typed};
use super::*;
use crate::features::launcher::files::RecentFile;
use crate::features::launcher::files::rank::tests::file;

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
    let mut l = all_with_files(LauncherConfig::default(), files.clone());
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
    let mut l = crate::features::launcher::actions::tests::launcher(extra);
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
    l.config.open.clear();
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
    assert_eq!(l.action_list.as_ref().map(|a| a.picked), Some(3), "no wrap below the last action");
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
    let mut l = launcher();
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
