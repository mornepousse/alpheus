//! Where the workspace's crates are, for the guardrail tests that read another crate's files: a
//! crate is found by its name, so no test spells the group folder it sits in.

use std::path::{Path, PathBuf};

/// Every crate's folder: those of `crates/` that hold a manifest, and those of its group folders.
pub fn crate_dirs() -> Vec<PathBuf> {
    fn below(dir: &Path) -> impl Iterator<Item = PathBuf> {
        std::fs::read_dir(dir).expect("a folder of crates/").flatten().map(|e| e.path()).filter(|p| p.is_dir())
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().find(|p| p.ends_with("crates")).expect("crates/");
    let is_crate = |p: &PathBuf| p.join("Cargo.toml").is_file();
    let mut out: Vec<PathBuf> =
        below(crates).flat_map(|p| if is_crate(&p) { vec![p] } else { below(&p).filter(is_crate).collect() }).collect();
    out.sort();
    out
}

/// The folder of the crate `name`; an unknown name panics.
pub fn crate_dir(name: &str) -> PathBuf {
    crate_dirs().into_iter().find(|p| p.ends_with(name)).unwrap_or_else(|| panic!("no crate named {name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // A lookup that finds nothing would let every guardrail read no file and pass.
    #[test]
    fn every_group_s_crates_are_found_and_each_holds_its_manifest() {
        let dirs = crate_dirs();
        for name in ["core/alpheus-common", "shell/alpheus-daemon", "control/alpheus-center", "guard/alpheus-lock"] {
            assert!(dirs.iter().any(|p| p.ends_with(name)), "{name} not found");
        }
        assert!(dirs.iter().all(|p| p.join("Cargo.toml").is_file()));
    }

    #[test]
    fn a_crate_is_found_by_its_name_in_its_group_folder() {
        let dir = crate_dir("alpheus-ipc");
        assert!(dir.ends_with("shell/alpheus-ipc"), "{}", dir.display());
        assert!(dir.join("src/lib.rs").is_file());
    }
}
