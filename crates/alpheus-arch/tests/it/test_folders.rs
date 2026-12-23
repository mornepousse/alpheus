//! A folder named `tests` under a crate's `src/` holds test code only. The daemon's guards over
//! production code (file size, log lines, long functions) skip every file of such a folder by its
//! place, so the place must be earned: the folder's parent declares it `#[cfg(test)] mod tests;`,
//! the attribute on the declaration itself. Production code cannot hide in a folder of that name.

use std::path::{Path, PathBuf};

use crate::source::{find_word, mask, members, read, root};

/// Every folder named `tests` under `dir`, sorted; one inside another is the outer one's business.
fn test_folders(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for p in std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            if p.file_name().is_some_and(|n| n == "tests") {
                out.push(p);
            } else {
                stack.push(p);
            }
        }
    }
    out.sort();
    out
}

/// The files that may declare the module of the folder `parent`: its `mod.rs`, its `<parent>.rs`,
/// or the crate's root when `parent` is `src`.
fn declarers(parent: &Path) -> Vec<PathBuf> {
    let mut out = vec![parent.join("mod.rs"), parent.with_extension("rs")];
    if parent.file_name().is_some_and(|n| n == "src") {
        out.extend([parent.join("lib.rs"), parent.join("main.rs")]);
    }
    out.retain(|p| p.is_file());
    out
}

/// Whether `src` declares `mod tests;` with `#[cfg(test)]` among the attributes of that very
/// declaration (what stands between the item before it and the `mod`).
fn declares_tests_under_cfg_test(src: &str) -> bool {
    let code = mask(src).code;
    let mut from = 0;
    while let Some(at) = find_word(&code[from..], "mod").map(|p| from + p) {
        from = at + 3;
        if code[from..].trim_start().strip_prefix("tests").is_none_or(|rest| !rest.trim_start().starts_with(';')) {
            continue;
        }
        let item = code[..at].rfind([';', '{', '}']).map_or(0, |p| p + 1);
        if code[item..at].split_whitespace().collect::<String>().contains("#[cfg(test)]") {
            return true;
        }
    }
    false
}

#[test]
fn every_tests_folder_is_declared_under_cfg_test() {
    let root = root();
    let mut faults = Vec::new();
    let mut seen = 0;
    for (_, dir) in members(&root) {
        for folder in test_folders(&dir.join("src")) {
            seen += 1;
            let parent = folder.parent().expect("a tests folder has a parent");
            if !declarers(parent).iter().any(|f| declares_tests_under_cfg_test(&read(f))) {
                faults.push(format!(
                    "{} is not declared `#[cfg(test)] mod tests;` by its parent: a folder named tests holds test code only",
                    folder.strip_prefix(&root).unwrap().display()
                ));
            }
        }
    }
    assert!(seen >= 13, "the tests folders were found: {seen}");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_tests_folder_reading_bites() {
    assert!(declares_tests_under_cfg_test("mod a;\n\n#[cfg(test)]\nmod tests;\n"));
    assert!(declares_tests_under_cfg_test("#[cfg(test)]\n#[allow(dead_code)]\npub(crate) mod tests;\n"));
    assert!(!declares_tests_under_cfg_test("#[cfg(test)]\nmod testing;\nmod tests;\n"), "the attribute of the item before");
    assert!(!declares_tests_under_cfg_test("pub mod tests;\n"), "no attribute");
    assert!(!declares_tests_under_cfg_test("// #[cfg(test)]\nmod tests;\n"), "a comment is no attribute");
    assert!(!declares_tests_under_cfg_test("#[cfg(not(test))]\nmod tests;\n"), "the opposite attribute");
    assert!(!declares_tests_under_cfg_test("#[cfg(test)]\nmod tests_support;\n"), "another module");
}
