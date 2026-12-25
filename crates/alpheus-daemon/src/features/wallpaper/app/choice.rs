//! The name the daemon applies on its own: the remembered one at start, the folder's next one.
//!
//! It also says what a change of the folder asks.

use crate::features::wallpaper::next_after;
use alpheus_base::files::images::{MAX_FILES, is_image_name, list, resolve_dir};
use alpheus_base::files::state_file::is_plain_name;
use alpheus_base::files::state_file::read_wallpaper;
use alpheus_config::wallpaper::WallpaperConfig;
use std::path::{Path, PathBuf};

/// A name the daemon applies on its own, and whether `then` follows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    pub name: String,
    pub run_then: bool,
}

/// What the start does about the remembered name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Start {
    /// Nothing remembered, or the feature is off, or the file is gone: quiet.
    Nothing,
    /// A file of the folder that is not a listed image (a name left in the folder, such as a `.webp`).
    /// The name stays on disk; one word says why the colour shows.
    Unlisted,
    Apply(Choice),
}

/// What a change of `[wallpaper] dir` asks of the backdrops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DirChange {
    /// No folder any more: the backdrops go.
    Drop,
    /// A folder: the outputs get their backdrops, and what the start does with the remembered name,
    /// looked up in this folder.
    Show(Start),
}

/// The name to apply at start: with the feature on and `remember` set, the remembered name when it
/// is still an image file of the folder. `then` does not follow (the colour files it writes are
/// already there). Off, nothing is read.
pub(crate) fn start_choice(w: &WallpaperConfig, state_dir: &Path, home: Option<&Path>) -> Start {
    if !w.enabled() || !w.remember {
        return Start::Nothing;
    }
    let Some(dir) = resolve_dir(&w.dir, home) else { return Start::Nothing };
    // `read_wallpaper` refuses a name with a `/`, `..` or NUL: the join stays in the folder.
    let Some(name) = read_wallpaper(state_dir) else { return Start::Nothing };
    // Checked here too so that a remembered file since removed is skipped quietly instead of
    // logged at every login.
    if !std::fs::metadata(dir.join(&name)).is_ok_and(|m| m.is_file()) {
        return Start::Nothing;
    }
    if is_image_name(&name) { Start::Apply(Choice { name, run_then: false }) } else { Start::Unlisted }
}

/// The name for `--wallpaper next`: the folder's name after the current one (the first when none,
/// or when it is no longer listed), with `then`. The current one is `last`, the name the running
/// daemon last applied; before any, the remembered name (none with `remember = false`). Memory
/// first: a save that failed leaves a stale name on disk, on which every `next` would land again.
/// Err: the fixed words of the reply.
pub(crate) fn next_choice(w: &WallpaperConfig, state_dir: &Path, home: Option<&Path>, last: Option<&str>) -> Result<Choice, &'static str> {
    if !w.enabled() {
        return Err("wallpaper is off");
    }
    let dir = resolve_dir(&w.dir, home).ok_or("the folder cannot be read")?;
    let listing = list(&dir, MAX_FILES).map_err(|_| "the folder cannot be read")?;
    let current = last.map(str::to_owned).or_else(|| w.remember.then(|| read_wallpaper(state_dir)).flatten());
    let name = next_after(&listing.names, current.as_deref()).ok_or("no image in the folder")?;
    Ok(Choice { name: name.to_string(), run_then: true })
}

/// What `w` (the configuration with the change in) asks of the backdrops.
pub(crate) fn dir_change(w: &WallpaperConfig, state_dir: &Path, home: Option<&Path>) -> DirChange {
    if w.enabled() { DirChange::Show(start_choice(w, state_dir, home)) } else { DirChange::Drop }
}

/// The home a `~/` folder resolves against: `$HOME` when absolute.
pub(super) fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute())
}

/// Whether `name` may start a decode: a plain image name of the folder (no `/`, never `.` or `..`,
/// no NUL, a listed extension), so the path joined to the folder never leaves it.
pub(super) fn startable_name(name: &str) -> bool {
    is_plain_name(name) && is_image_name(name)
}
