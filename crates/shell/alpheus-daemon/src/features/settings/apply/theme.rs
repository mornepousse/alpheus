//! The theme page's changes, carried to what is running.
//!
//! The resolver reads the saved keys over theme.toml again at once (the same path a hand edit of theme.toml takes), so the colours, the
//! style, the module colours, the opacity and the mode file the TUI reads follow without waiting
//! for an inotify event, which a set does not raise.

use crate::features::settings::applied::Applied;
use crate::wayland::App;
use alpheus_common::settings::keys::Key;

pub(super) fn apply(app: &mut App, _key: &'static Key) -> Applied {
    app.theme_changed();
    Applied::Now
}
