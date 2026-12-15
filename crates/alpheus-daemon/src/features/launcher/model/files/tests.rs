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
