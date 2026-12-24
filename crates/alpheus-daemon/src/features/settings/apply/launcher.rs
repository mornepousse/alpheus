//! The launcher page's changes, carried to what is running. The launcher reads its values from
//! memory at each open (`host::read_config`), so a saved key is in effect at the next open and
//! there is nothing to carry it to.
//!
//! Never:
//! - delete a file because a key went to 0 (`query_history = 0` only stops keeping searches: the
//!   ones kept stay on disk, as `recent_files = 0` stops listing and removes nothing);
//! - read `launcher.toml` here: a launcher read goes through `load_over` / `read_config`.

use crate::features::settings::applied::Applied;
use crate::wayland::App;
use alpheus_common::settings::keys::Key;

/// What a launcher key's change reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reach {
    /// Nothing running: the next open reads it.
    Open,
    /// The wallpaper's folder: backdrops are created or freed in place. `remember` is not here: the
    /// next set or `next` reads it, and a name already remembered stays on disk either way.
    Folder,
}

pub(super) fn reach(key: &Key) -> Reach {
    match key.path {
        "launcher.wallpaper.dir" => Reach::Folder,
        _ => Reach::Open,
    }
}

pub(super) fn apply(app: &mut App, key: &'static Key) -> Applied {
    match reach(key) {
        Reach::Open => {}
        Reach::Folder => app.wallpaper_dir_changed(),
    }
    Applied::Now
}
