//! What one activation of the launcher runs with.

use alpheus_bar::launch::run::RunContext;
use std::path::Path;

/// The context of a launch every feature shares (`alpheus-bar`'s `RunContext`: the executor, the
/// scope, the `$PATH` the scan used, kept as the single copy on `Launcher::path_dirs` and cloned
/// out by the caller for this borrow), and where the launch history is written, which is the
/// launcher's alone.
pub struct Launch<'a> {
    run: RunContext<'a>,
    history_path: Option<&'a Path>,
}

impl<'a> Launch<'a> {
    /// `history_path` is `None` when the history is disabled or there is no state dir.
    pub fn new(run: RunContext<'a>, history_path: Option<&'a Path>) -> Launch<'a> {
        Launch { run, history_path }
    }

    pub(super) fn run(&self) -> &RunContext<'a> {
        &self.run
    }

    pub(super) fn history_path(&self) -> Option<&'a Path> {
        self.history_path
    }
}
