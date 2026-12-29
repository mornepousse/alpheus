//! The program an app or a command names: an Exec value's first word, a command's path, a window's app.

#[cfg(test)]
use crate::matching::ranker::{cmp_ci, id_and_last};
#[cfg(test)]
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use alpheus_launcher_kit::desktop::exec_context::{ExecContext, exec_argv};
#[cfg(test)]
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

/// First app whose StartupWMClass, id without ".desktop", last dot-segment of
/// that id, or Exec program basename equals `class` case-insensitively (full Unicode case
/// folding, not just ASCII: a class in Cyrillic or accented Latin still matches).
#[cfg(test)]
pub fn app_for_window(apps: &[DesktopEntry], class: &str) -> Option<usize> {
    if class.is_empty() {
        return None;
    }
    let eq = |a: &str| cmp_ci(a, class) == Ordering::Equal;
    apps.iter().position(|e| {
        let (id, last) = id_and_last(&e.id);
        e.startup_wm_class.as_deref().is_some_and(eq) || eq(id) || eq(last) || exec_program(&e.exec).is_some_and(|p| eq(&p))
    })
}

/// Full path of a $PATH command, the first of `path_dirs` where it is an actual file ("btop"
/// → the first ".../btop" found); None when it is not there (removed since the scan, or
/// `path_dirs` not known yet — the preview then falls back to naming $PATH alone). Resolved
/// at preview time, not kept: the catalog's `commands` are names only.
pub fn command_path(path_dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    path_dirs.iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// Basename of the first argv word of an Exec value ("env FOO=1 bar" →
/// "env"), through `exec_argv`'s own quoting (single quotes, a backslash
/// outside quotes, field codes) rather than a hand-rolled subset of it: a
/// name and icon are never relevant to just naming the program, so an
/// empty/absent placeholder context stands in for the real one.
pub fn exec_program(exec: &str) -> Option<String> {
    let ctx = ExecContext { name: "", icon: None, path: Path::new("") };
    let word = exec_argv(exec, &ctx).ok()?.into_iter().next()?;
    let base = word.rsplit('/').next().unwrap_or("");
    (!base.is_empty()).then_some(base.to_string())
}
