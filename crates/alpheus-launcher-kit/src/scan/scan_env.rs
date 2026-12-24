//! `ScanEnv`, where a scan looks: the applications folders, `$PATH`, the locale and the desktops.

use crate::desktop::locale::Locale;
use crate::files::recent_plan::RecentPlan;
use alpheus_common::exec::path_dirs::path_dirs;
use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanEnv {
    /// `"<dir>/applications"` for $XDG_DATA_HOME (default ~/.local/share) then each $XDG_DATA_DIRS
    /// entry (default /usr/local/share:/usr/share), in that priority order, duplicates removed.
    pub app_dirs: Vec<PathBuf>,
    /// $PATH entries in order, empty and duplicate entries removed.
    pub path_dirs: Vec<PathBuf>,
    pub locale: Option<Locale>,
    pub desktops: Vec<String>,
    /// The recent files' read, only for the app launcher with `recent_files` above 0; never set by
    /// `from_env`.
    pub recent: Option<RecentPlan>,
}

impl ScanEnv {
    /// Relative entries are dropped too (XDG spec; "." in $PATH is never searched).
    pub fn from_env(var: impl Fn(&str) -> Option<OsString>) -> ScanEnv {
        let absolute = |p: PathBuf| p.is_absolute().then_some(p);
        let split = |name: &str| -> Vec<PathBuf> {
            var(name).map(|v| std::env::split_paths(&v).filter_map(absolute).collect()).unwrap_or_default()
        };
        let data_home = var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .and_then(absolute)
            .or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".local/share")).and_then(absolute));
        let mut data_dirs = split("XDG_DATA_DIRS");
        if data_dirs.is_empty() {
            data_dirs = vec![PathBuf::from("/usr/local/share"), PathBuf::from("/usr/share")];
        }
        let desktops = var("XDG_CURRENT_DESKTOP")
            .and_then(|v| v.into_string().ok())
            .map(|v| v.split(':').filter(|d| !d.is_empty()).map(str::to_string).collect())
            .unwrap_or_default();
        ScanEnv {
            app_dirs: unique(data_home.into_iter().chain(data_dirs).map(|d| d.join("applications"))),
            path_dirs: path_dirs(&var),
            locale: Locale::from_env(|k| var(k).and_then(|v| v.into_string().ok())),
            desktops,
            recent: None,
        }
    }

    /// This environment with the recent files' read set (`RecentPlan::from_env` gives none when off).
    pub fn with_recent(mut self, plan: Option<RecentPlan>) -> ScanEnv {
        self.recent = plan;
        self
    }
}

fn unique(dirs: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for d in dirs {
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}
