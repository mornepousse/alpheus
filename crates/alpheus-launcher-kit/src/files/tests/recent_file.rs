use crate::files::file_kind::FileKind;
use crate::files::recent_file::RecentFile;

fn at(path: &str) -> RecentFile {
    RecentFile {
        path: path.into(),
        href: String::new(),
        recency: 0,
        kind: FileKind::File,
        mime: None,
        remote: false,
        missing: false,
        facts: None,
    }
}

#[test]
fn name_and_parent() {
    for (p, name, parent) in [
        ("/home/user/Documents/report.pdf", "report.pdf", "/home/user/Documents"),
        ("/a", "a", "/"),
        ("/", "/", "/"),
        ("/home/user/Projects/", "Projects", "/home/user"),
        ("/home/user/\u{263A}\u{263A}.txt", "\u{263A}\u{263A}.txt", "/home/user"),
    ] {
        let f = at(p);
        assert_eq!((f.name(), f.parent()), (name, parent), "{p}");
    }
}
