use super::*;
use crate::features::launcher::files::FileKind;
use MAX_RESULTS;

pub(crate) fn file(path: &str, folder: bool) -> RecentFile {
    RecentFile {
        path: path.into(),
        href: format!("file://{path}"),
        recency: 0,
        kind: if folder { FileKind::Folder } else { FileKind::File },
        mime: None,
        remote: false,
        missing: false,
        facts: None,
    }
}

fn indices(hits: &[Hit]) -> Vec<usize> {
    hits.iter()
        .map(|h| match h.source {
            Source::File(i) => i,
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn files_mode_empty_lists_newest_first() {
    let files = [file("/home/user/a.txt", false), file("/home/user/b.txt", false), file("/home/user/c", true)];
    let hits = Ranker::new().rank_files("  ", &files);
    assert_eq!(indices(&hits), [0, 1, 2], "the list's order, which is newest first");
    assert!(hits.iter().all(|h| h.score == 0 && h.frecency == 0));
    let many: Vec<RecentFile> = (0..MAX_RESULTS + 10).map(|i| file(&format!("/home/user/f{i}"), false)).collect();
    assert_eq!(Ranker::new().rank_files("", &many).len(), MAX_RESULTS);
}

#[test]
fn files_mode_typed_ranks_the_name() {
    let files = [
        file("/home/user/Documents/report.pdf", false),
        file("/home/user/notes.txt", false),
        file("/home/user/reports", true),
        file("/home/user/rep/x.txt", false),
    ];
    let hits = Ranker::new().rank_files("rep", &files);
    let mut got = indices(&hits);
    got.sort_unstable();
    assert_eq!(got, [0, 2], "the name matches; a path match alone does not count");
    assert!(hits.iter().all(|h| h.score > 0 && h.frecency == 0));
}

#[test]
fn equal_scores_keep_the_lists_order() {
    let files = [file("/a/note", false), file("/b/note", false), file("/c/note", false)];
    assert_eq!(indices(&Ranker::new().rank_files("note", &files)), [0, 1, 2]);
}

#[test]
fn word_prefix_table() {
    for (name, needle, want) in [
        ("Annual-Report 2024.pdf", "rep", true),
        ("annual report", "an rep", true),
        ("prepare.txt", "rep", false),
        ("Été.txt", "été", true),
        ("Annual-Report 2024.pdf", "annual-r", true),
        ("Annual-Report 2024.pdf", "port", false),
        ("Annual-Report 2024.pdf", "2024", true),
        ("x", " ", false),
        ("x", "", false),
        ("report.pdf", "rep xyz", false),
    ] {
        assert_eq!(word_prefix_match(name, needle), want, "{name:?} {needle:?}");
    }
}

fn app_hits(n: usize) -> Vec<Hit> {
    (0..n).map(|i| Hit { source: Source::App(i), score: 10, frecency: 0 }).collect()
}

fn sources(hits: &[Hit]) -> Vec<Source> {
    hits.iter().map(|h| h.source).collect()
}

#[test]
fn all_mode_puts_three_files_after_the_third_result() {
    let files = [
        file("/d/report1", false),
        file("/d/other", false),
        file("/d/report2", false),
        file("/d/report3", false),
        file("/d/report4", false),
    ];
    let (a, f) = (Source::App, Source::File);
    let mut hits = app_hits(5);
    mix_into_all(&mut hits, &files, "re");
    assert_eq!(sources(&hits), [a(0), a(1), a(2), f(0), f(2), f(3), a(3), a(4)], "the first three in list order that match");
    let mut hits = app_hits(1);
    mix_into_all(&mut hits, &files, "re");
    assert_eq!(sources(&hits), [a(0), f(0), f(2), f(3)]);
    let mut hits = Vec::new();
    mix_into_all(&mut hits, &files, "re");
    assert_eq!(sources(&hits), [f(0), f(2), f(3)]);
}

#[test]
fn a_query_under_two_characters_mixes_nothing() {
    let files = [file("/d/report", false)];
    for q in ["", " ", "r", " r "] {
        let mut hits = app_hits(2);
        mix_into_all(&mut hits, &files, q);
        assert_eq!(hits.len(), 2, "{q:?}");
    }
}

/// A full list stays at `MAX_RESULTS`: the files go in, the last app results go out.
#[test]
fn the_mix_never_pushes_the_results_past_the_maximum() {
    let files = [file("/d/report1", false), file("/d/report2", false), file("/d/report3", false)];
    let mut hits = app_hits(MAX_RESULTS);
    mix_into_all(&mut hits, &files, "re");
    assert_eq!(hits.len(), MAX_RESULTS);
    assert_eq!(hits.iter().filter(|h| matches!(h.source, Source::File(_))).count(), 3, "the files are in");
    assert_eq!(hits.last().map(|h| h.source), Some(Source::App(496)), "the three last apps went out");
}
