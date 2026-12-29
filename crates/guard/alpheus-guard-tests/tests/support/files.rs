//! The `.rs` file walker of the guard group's source-reading tests.

use std::path::{Path, PathBuf};

/// Every `.rs` file below `dir`, with its text.
pub fn files_under(dir: &Path) -> Vec<(PathBuf, String)> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let mut f = Vec::new();
    walk(dir, &mut f);
    f.into_iter()
        .map(|p| {
            let t = std::fs::read_to_string(&p).unwrap();
            (p, t)
        })
        .collect()
}

/// Whether a file under a crate's `src/` is test code by its place: a `tests.rs`, or any file under
/// a folder named `tests`. Only the path below the last `src` is read.
pub fn is_test_file(path: &Path) -> bool {
    let parts: Vec<_> = path.components().map(|c| c.as_os_str()).collect();
    let below = parts.iter().rposition(|c| *c == "src").map_or(&parts[..], |at| &parts[at + 1..]);
    let Some((name, folders)) = below.split_last() else { return false };
    *name == "tests.rs" || folders.iter().any(|c| *c == "tests")
}
