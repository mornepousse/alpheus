//! `PreviewEnv`, where the thumbnails are and which mount table says what is remote.

use std::ffi::OsString;
use std::path::PathBuf;

/// Where the thumbnails are, and the mount table that says which paths are remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewEnv {
    pub cache_home: PathBuf,
    pub mountinfo: PathBuf,
}

impl PreviewEnv {
    /// `$XDG_CACHE_HOME` (absolute) or `$HOME/.cache`; `None` when neither is known.
    pub fn from_env(var: impl Fn(&str) -> Option<OsString>) -> Option<PreviewEnv> {
        let cache_home = match var("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()) {
            Some(p) => p,
            None => PathBuf::from(var("HOME").filter(|h| !h.is_empty())?).join(".cache"),
        };
        Some(PreviewEnv { cache_home, mountinfo: PathBuf::from("/proc/self/mountinfo") })
    }
}
