//! The refresh: the steps of the host run through an `Applier`, every owner call guarded.

use super::*;

/// What the root does for each step. The owners' own calls sit behind it; a close, the one step that
/// runs several of them, is guarded here.
pub(crate) trait Applier {
    fn host(&mut self) -> &mut Host;
    /// What is shown, read from the owners.
    fn facts(&self) -> Facts;
    /// The fallible parts of opening `host().current()`: tears nothing down.
    fn prepare(&mut self) -> Result<(), Refusal>;
    /// Flush the owner, drop its surface, tell it `closed`: in that order, nothing left behind.
    fn close(&mut self, target: Shown, why: Why);
    /// After a panic in `close`: the owner is dropped by its own fail path, never called again.
    fn fail(&mut self, target: Shown);
    /// The surface of `host().current()`, from what `prepare` made.
    fn open(&mut self) -> Result<(), Refusal>;
    fn keyboard(&mut self, wanted: bool);
    fn paint(&mut self, rows: Boxed);
}

/// Runs the host's steps until it is settled or `MAX_STEPS` is reached.
pub(crate) fn refresh(_a: &mut impl Applier) {
    todo!("the refresh loop")
}
