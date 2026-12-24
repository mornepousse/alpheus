//! What a decode is for, and what its end leads to.

use crate::features::wallpaper::job::intent::Intent;

/// What a decode is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// A new choice: `then` runs and the name is saved when it succeeds, as asked.
    Set { run_then: bool, remember: bool },
    /// The chosen name again, for the sizes that lack it (an output added or resized).
    Refresh,
}

/// The intent that puts the screens back on `last` after a current Set was refused: an earlier,
/// superseded Set may have painted some outputs with an image that never became the chosen one.
pub fn repair(purpose: Purpose, ok: bool, last: Option<&str>) -> Option<Intent> {
    match (purpose, ok, last) {
        (Purpose::Set { .. }, false, Some(name)) => Some(Intent { name: name.into(), purpose: Purpose::Refresh }),
        _ => None,
    }
}

/// What a finished intent leads to: (save the name, run `then`).
pub fn after(purpose: Purpose, ok: bool) -> (bool, bool) {
    match purpose {
        Purpose::Set { run_then, remember } => (ok && remember, ok && run_then),
        Purpose::Refresh => (false, false),
    }
}
