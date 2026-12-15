//! The reading itself (the queue, the engine, the player). A stub until the queue lands: the
//! sentences are wiped and nothing is read (the branch is not merged before then).

use super::Source;
use crate::wayland::App;
use alpheus_common::launcher_ipc::wipe;

/// Starts reading `sentences` that came from `source`.
pub(super) fn begin(_app: &mut App, _source: Source, mut sentences: Vec<String>) {
    sentences.iter_mut().for_each(wipe);
}
