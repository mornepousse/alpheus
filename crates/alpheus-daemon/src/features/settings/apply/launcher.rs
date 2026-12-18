//! The launcher page's changes, carried to what is running. The launcher reads its values from
//! memory at each open (`host::read_config`), so a saved key is in effect at the next open and
//! there is nothing to carry it to.
//!
//! Never:
//! - delete a file because a key went to 0 (`query_history = 0` only stops keeping searches: the
//!   ones kept stay on disk, as `recent_files = 0` stops listing and removes nothing);
//! - read `launcher.toml` here: a launcher read goes through `load_over` / `read_config`.

use crate::features::settings::Applied;
use crate::wayland::App;
use alpheus_common::settings::keys::Key;

/// What a launcher key's change reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// Nothing running: the next open reads it.
    Open,
}

fn reach(_key: &Key) -> Reach {
    Reach::Open
}

pub(super) fn apply(_app: &mut App, key: &'static Key) -> Applied {
    match reach(key) {
        Reach::Open => Applied::Now,
    }
}

#[cfg(test)]
mod tests;
