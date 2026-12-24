//! `RecentPlan`, what one read of the recent files reads: the xbel, the mount table, the limit.

use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentPlan {
    pub xbel: PathBuf,
    pub mountinfo: PathBuf,
    pub limit: usize,
}

impl RecentPlan {
    /// `$XDG_DATA_HOME` (absolute) or `$HOME/.local/share`, then `recently-used.xbel`. `None` when
    /// `limit` is 0 or no base directory is known.
    pub fn from_env(var: impl Fn(&str) -> Option<OsString>, limit: usize) -> Option<RecentPlan> {
        if limit == 0 {
            return None;
        }
        let absolute = |p: PathBuf| p.is_absolute().then_some(p);
        let base = var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .and_then(absolute)
            .or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".local/share")).and_then(absolute))?;
        Some(RecentPlan { xbel: base.join("recently-used.xbel"), mountinfo: PathBuf::from("/proc/self/mountinfo"), limit })
    }
}
