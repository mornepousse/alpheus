//! `Roots`, the files the walk starts from.

use crate::tools::binds::dialect::Dialect;
use std::ffi::OsString;
use std::path::PathBuf;

/// The first files of a load: `Each` reads every one (`binds_files`), `FirstOf` only the first
/// readable one (a dialect's default places).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Roots {
    Each(Vec<PathBuf>),
    FirstOf(Vec<PathBuf>),
}

/// The files a load starts from: `binds_files` (`~/` expanded from HOME) when any, else the
/// dialect's config under `$XDG_CONFIG_HOME` (absolute only), else under `~/.config`; for Sway,
/// `/etc/sway/config` after it, read only when the user's is not.
pub fn roots(dialect: Dialect, var: impl Fn(&str) -> Option<OsString>, binds_files: &[String]) -> Roots {
    let home = var("HOME").map(PathBuf::from).filter(|h| h.is_absolute());
    if !binds_files.is_empty() {
        let expand = |p: &String| match (p.strip_prefix("~/"), &home) {
            (Some(rest), Some(h)) => h.join(rest),
            _ => PathBuf::from(p),
        };
        return Roots::Each(binds_files.iter().map(expand).collect());
    }
    let config = var("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| home.map(|h| h.join(".config")));
    let file = match dialect {
        Dialect::Mango => "mango/config.conf",
        Dialect::Sway => "sway/config",
    };
    let mut first: Vec<PathBuf> = config.map(|c| c.join(file)).into_iter().collect();
    if dialect == Dialect::Sway {
        // Sway itself falls back to the system's config when the user has none.
        first.push(PathBuf::from("/etc/sway/config"));
    }
    Roots::FirstOf(first)
}
