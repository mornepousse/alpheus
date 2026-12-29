//! No symbolic link under a crate's `src/` or `tests/`. A fixture belongs to the crate whose reader
//! it feeds; a test of another crate names the owner's file by its path. A link hides the owner,
//! is followed by every file walker of the tests as if the file were there twice, and does not
//! survive every checkout.

use std::path::{Path, PathBuf};

use crate::source::root;

/// Every symbolic link under `dir`, a link to a folder included; a link is named, never followed.
fn links_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => out.push(path),
            Ok(meta) if meta.is_dir() => out.extend(links_under(&path)),
            _ => {}
        }
    }
    out
}

#[test]
fn no_crate_holds_a_symbolic_link_in_its_sources_or_its_tests() {
    // A folder of `crates/` is a crate, or a group folder that holds crates.
    let folders = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir).expect("a folder of crates/").flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()
    };
    let crates = folders(&root().join("crates"));
    let crates = crates.into_iter().flat_map(|p| if p.join("Cargo.toml").is_file() { vec![p] } else { folders(&p) });
    let mut walked = 0;
    let mut found = Vec::new();
    for krate in crates {
        for sub in ["src", "tests"] {
            walked += usize::from(krate.join(sub).is_dir());
            found.extend(links_under(&krate.join(sub)));
        }
    }
    assert!(walked > 30, "the crates' folders were not walked: {walked}");
    assert_eq!(found, Vec::<PathBuf>::new(), "a symbolic link: name the owning crate's file by its path instead");
}

#[test]
fn a_planted_link_to_a_file_or_to_a_folder_is_found_and_not_followed() {
    let dir = std::env::temp_dir().join(format!("alpheus-arch-links-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests/fixtures")).unwrap();
    std::fs::write(dir.join("tests/real.json"), "{}").unwrap();
    assert!(links_under(&dir).is_empty(), "a plain file is no link");
    std::os::unix::fs::symlink("../real.json", dir.join("tests/fixtures/linked.json")).unwrap();
    std::os::unix::fs::symlink("fixtures", dir.join("tests/again")).unwrap();
    std::os::unix::fs::symlink("nowhere", dir.join("tests/fixtures/dangling.json")).unwrap();
    let mut found: Vec<String> = links_under(&dir).iter().map(|p| p.strip_prefix(&dir).unwrap().to_string_lossy().into_owned()).collect();
    found.sort();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(found, ["tests/again", "tests/fixtures/dangling.json", "tests/fixtures/linked.json"]);
}
