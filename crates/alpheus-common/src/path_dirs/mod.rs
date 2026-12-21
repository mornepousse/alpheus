//! The directories of `$PATH`: absolute entries only, in order, each once.
//!
//! Never: a relative entry (`.` is never searched), the real environment (the caller passes `var`).

use std::ffi::OsString;
use std::path::PathBuf;

/// `$PATH` read through `var`, its absolute entries in order without repeats.
pub fn path_dirs(var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for dir in var("PATH").iter().flat_map(std::env::split_paths).filter(|d| d.is_absolute()) {
        if !out.contains(&dir) {
            out.push(dir);
        }
    }
    out
}

#[cfg(test)]
mod tests;
