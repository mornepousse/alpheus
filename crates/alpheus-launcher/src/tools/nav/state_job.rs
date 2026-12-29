//! `StateJob`, one toggle whose state is to be read.

use alpheus_common::exec::argv::Argv;

/// One `state` to read: the catalog entry, its 1-based position in launcher.toml (what a log names
/// it by) and its argv.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateJob {
    pub entry: usize,
    pub position: usize,
    pub argv: Argv,
}
