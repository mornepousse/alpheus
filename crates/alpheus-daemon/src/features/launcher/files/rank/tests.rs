use super::*;
use crate::features::launcher::files::FileKind;
use crate::features::launcher::matching::MAX_RESULTS;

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
