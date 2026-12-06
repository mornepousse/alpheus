//! The `.rs` file walker shared by the source-reading tests.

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

/// The `.rs` files under `folder` that a guard's file list neither names nor excludes, named
/// relative to `folder`'s parent (`quick/more.rs` for `src/quick/more.rs`, as the lists write
/// them). A list entry names one file, or every file under it when it ends in `/`; so does an
/// `excluded` entry, `(name, reason)`, whose reason must say why the file is out of the guard
/// (an empty one panics). Test code (`tests.rs`, a `tests/` folder) is not production code and is
/// skipped. It is the other direction of a "this list names a file that does not exist" check: a
/// new file in a guarded folder fails the guard until it is listed or excluded.
#[allow(dead_code)]
pub fn folder_fully_listed(list: &[&str], folder: &Path, excluded: &[(&str, &str)]) -> Vec<String> {
    for (name, reason) in excluded {
        assert!(!reason.trim().is_empty(), "the exclusion of {name} has no reason");
    }
    let names = |entry: &str, name: &str| if entry.ends_with('/') { name.starts_with(entry) } else { name == entry };
    let parent = folder.parent().expect("a folder below a parent");
    let mut missing: Vec<String> = files_under(folder)
        .into_iter()
        .filter_map(|(p, _)| {
            let rel = p.strip_prefix(parent).ok()?;
            if rel.components().any(|c| c.as_os_str() == "tests") || rel.file_name().is_some_and(|n| n == "tests.rs") {
                return None;
            }
            Some(rel.to_string_lossy().into_owned())
        })
        .filter(|name| !list.iter().any(|e| names(e, name)) && !excluded.iter().any(|(e, _)| names(e, name)))
        .collect();
    missing.sort();
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder `<tmp>/<unique>/quick` holding `files`, removed on drop.
    struct Fixture(PathBuf);
    impl Fixture {
        fn new(tag: &str, files: &[&str]) -> Self {
            let root = std::env::temp_dir().join(format!("alpheus-files-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for f in files {
                let p = root.join(f);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, "").unwrap();
            }
            Fixture(root)
        }
        fn quick(&self) -> PathBuf {
            self.0.join("quick")
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_unlisted_sibling_is_returned() {
        let fx = Fixture::new("unlisted", &["quick/mod.rs", "quick/more.rs", "quick/sub/deep.rs"]);
        assert_eq!(folder_fully_listed(&["quick/mod.rs"], &fx.quick(), &[]), ["quick/more.rs", "quick/sub/deep.rs"]);
        assert!(folder_fully_listed(&["quick/mod.rs", "quick/more.rs", "quick/sub/"], &fx.quick(), &[]).is_empty());
    }

    #[test]
    fn an_excluded_file_is_not_returned() {
        let fx = Fixture::new("excluded", &["quick/mod.rs", "quick/more.rs", "quick/sub/deep.rs", "quick/tests.rs", "quick/tests/a.rs"]);
        let excluded = [("quick/more.rs", "runs commands"), ("quick/sub/", "a folder of runners")];
        assert!(folder_fully_listed(&["quick/mod.rs"], &fx.quick(), &excluded).is_empty());
    }

    #[test]
    #[should_panic(expected = "has no reason")]
    fn an_exclusion_without_a_reason_panics() {
        let fx = Fixture::new("noreason", &["quick/mod.rs"]);
        folder_fully_listed(&["quick/mod.rs"], &fx.quick(), &[("quick/more.rs", " ")]);
    }
}
