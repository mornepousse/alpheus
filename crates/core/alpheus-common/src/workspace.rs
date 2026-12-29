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
