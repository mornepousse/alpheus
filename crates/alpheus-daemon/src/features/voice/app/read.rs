//! The reading itself (the queue, the engine, the player). A stub until the queue lands: the
//! sentences are wiped and nothing is read (the branch is not merged before then).

use super::Source;
use crate::wayland::App;
use alpheus_common::launcher_ipc::wipe;

/// Starts reading `sentences` that came from `source`.
pub(super) fn begin(_app: &mut App, _source: Source, mut sentences: Vec<String>) {
    sentences.iter_mut().for_each(wipe);
}

/// Stops a reading, if there is one (the dictation's key does it first: the microphone would
/// record the voice). Nothing reads yet.
pub(super) fn stop() {}
