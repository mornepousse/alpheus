//! `DesktopEntry`, one application the launcher lists, and the id of its file.

use super::desktop_action::DesktopAction;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    /// e.g. "org.mozilla.firefox.desktop"
    pub id: String,
    pub path: PathBuf,
    /// Localized.
    pub name: String,
    pub generic_name: Option<String>,
    pub comment: Option<String>,
    /// Localized list.
    pub keywords: Vec<String>,
    pub icon: Option<String>,
    /// Value-unescaped; field codes still present.
    pub exec: String,
    pub terminal: bool,
    pub startup_wm_class: Option<String>,
    /// In `Actions=` order, only those with a group, a Name and a valid Exec.
    pub actions: Vec<DesktopAction>,
}

/// `"<applications dir>/kde/foo.desktop"` → `"kde-foo.desktop"`; None if not a .desktop under it.
pub fn desktop_id(applications_dir: &Path, file: &Path) -> Option<String> {
    let relative = file.strip_prefix(applications_dir).ok()?;
    let mut parts = Vec::new();
    for c in relative.components() {
        match c {
            Component::Normal(p) => parts.push(p.to_str()?),
            _ => return None,
        }
    }
    let id = parts.join("-");
    (id.len() > ".desktop".len() && id.ends_with(".desktop")).then_some(id)
}
