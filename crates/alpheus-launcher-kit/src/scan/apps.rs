//! The scan of the applications folders: bounded walks, small reads, the first id wins.

use super::scan_env::ScanEnv;
use crate::desktop::desktop_entry::{DesktopEntry, desktop_id};
use crate::desktop::parse::parse;
use crate::desktop::parse_env::ParseEnv;
use crate::desktop::verdict::Verdict;
use alpheus_common::exec::scope::has_program;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub const MAX_APPS: usize = 4_096;
/// Larger .desktop files are skipped as invalid.
pub const MAX_DESKTOP_FILE: u64 = 64 * 1024;
/// Subdirectory depth under each applications dir.
pub const MAX_DEPTH: usize = 4;
/// Directory entries looked at per applications dir, whatever their kind
/// (bounds a pathological tree: thousands of other files, deep subdirectories).
pub(super) const MAX_FILES_PER_DIR: usize = 4 * MAX_APPS;

/// `.desktop` files under `dir`, sorted, and the number of directory entries
/// looked at: symlinks followed, at most MAX_DEPTH levels of subdirectories,
/// at most `budget` entries of any kind, unreadable dirs skipped, a directory
/// reached twice (symlink loop) walked once.
pub(super) fn desktop_files(dir: &Path, budget: usize) -> (Vec<PathBuf>, usize) {
    struct Walk {
        seen: HashSet<(u64, u64)>,
        out: Vec<PathBuf>,
        looked: usize,
        budget: usize,
    }
    fn walk(d: &Path, depth: usize, w: &mut Walk) {
        let Ok(meta) = fs::metadata(d) else { return };
        if !w.seen.insert((meta.dev(), meta.ino())) {
            return;
        }
        let Ok(entries) = fs::read_dir(d) else { return };
        // Sorted by file name so that, when two paths reach the same inode (a symlinked
        // subdirectory alias), the first one in that order always claims it — independent of
        // readdir's own order, which is unspecified. Bounded by the remaining budget: a
        // pathological directory is never fully materialized just to be sorted.
        let remaining = w.budget.saturating_sub(w.looked);
        let mut entries: Vec<_> = entries.flatten().take(remaining).collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            if w.looked >= w.budget {
                return;
            }
            w.looked += 1;
            let p = e.path();
            let Ok(m) = fs::metadata(&p) else { continue }; // dangling symlink
            if m.is_dir() {
                if depth < MAX_DEPTH {
                    walk(&p, depth + 1, w);
                }
            } else if m.is_file() && p.extension().is_some_and(|x| x == "desktop") {
                w.out.push(p);
            }
        }
    }
    let mut w = Walk { seen: HashSet::new(), out: Vec::new(), looked: 0, budget };
    walk(dir, 0, &mut w);
    w.out.sort();
    (w.out, w.looked)
}

/// None: unreadable, larger than MAX_DESKTOP_FILE, or not UTF-8.
fn read_small(file: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    File::open(file).ok()?.take(MAX_DESKTOP_FILE + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_DESKTOP_FILE {
        return None;
    }
    String::from_utf8(bytes).ok()
}

/// First occurrence of each desktop id claims it — a Mask verdict included — BEFORE filtering;
/// an invalid or unreadable file (or > MAX_DESKTOP_FILE) is as if absent, so a lower dir can supply that id.
pub fn scan_apps(env: &ScanEnv) -> Vec<DesktopEntry> {
    scan_apps_capped(env, MAX_APPS, MAX_FILES_PER_DIR)
}

/// `scan_apps` with its limits injected (tests use small ones).
pub(super) fn scan_apps_capped(env: &ScanEnv, max_apps: usize, entries_per_dir: usize) -> Vec<DesktopEntry> {
    let has = |program: &str| has_program(&env.path_dirs, program);
    let parse_env = ParseEnv { locale: env.locale.as_ref(), desktops: &env.desktops, has_program: &has };
    let mut claimed = HashSet::new();
    let mut apps = Vec::new();
    'dirs: for dir in &env.app_dirs {
        for file in desktop_files(dir, entries_per_dir).0 {
            let Some(id) = desktop_id(dir, &file) else { continue };
            if claimed.contains(&id) {
                continue;
            }
            let Some(text) = read_small(&file) else { continue };
            match parse(&id, &file, &text, &parse_env) {
                Err(_) => {}
                Ok(Verdict::Mask(_)) => {
                    claimed.insert(id);
                }
                Ok(Verdict::Show(entry)) => {
                    claimed.insert(id);
                    apps.push(entry);
                    if apps.len() >= max_apps {
                        break 'dirs;
                    }
                }
            }
        }
    }
    apps.sort_by_cached_key(|e| (e.name.to_lowercase(), e.id.clone()));
    apps
}
