use super::super::tests::{catalog, launcher, typed};
use super::*;
use crate::features::launcher::files::RecentFile;
use crate::features::launcher::files::rank::tests::file;

fn files_launcher(files: Vec<RecentFile>) -> Launcher {
    let mut l = launcher();
    let mut c = catalog();
    c.files = files;
    l.set_catalog(c);
    l
}

fn off() -> Launcher {
    let config = LauncherConfig::from_text("recent_files = 0").unwrap();
    let mut l = Launcher::for_apps(config, vec![], History::empty(200), 1_800_000_000);
    l.set_catalog(catalog());
    l
}

fn paths(l: &Launcher) -> Vec<&str> {
    let files = l.catalog.as_ref().map(|c| &c.files[..]).unwrap_or(&[]);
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
        Some(Source::File(i)) => l.catalog.as_ref().and_then(|c| c.files.get(i)).map(|f| f.path.clone()),
        _ => None,
    };
    assert_eq!(at(&l).as_deref(), Some("/home/user/notes.txt"));
    let mut c = catalog();
    c.files = vec![file("/home/user/b.txt", false), file("/home/user/a.txt", false), file("/home/user/notes.txt", false)];
    l.set_catalog(c);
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
