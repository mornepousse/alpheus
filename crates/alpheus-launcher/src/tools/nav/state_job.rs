//! `StateJob`, one toggle whose state is to be read.

/// One `state` to read: the catalog entry, its 1-based position in launcher.toml (what a log names
/// it by) and its argv.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateJob {
    pub entry: usize,
    pub position: usize,
    pub argv: Vec<String>,
}
