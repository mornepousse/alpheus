//! The launcher page's changes, carried to what is running. A stub until its lot: saved, read at the next start.

use crate::features::settings::Applied;
use crate::wayland::App;
use alpheus_common::settings::keys::Key;

pub(super) fn apply(_app: &mut App, _key: &'static Key) -> Applied {
    Applied::AtNextStart
}
