//! `Entries`, the lines of every source of one open.

use super::source_entry::SourceEntry;
use alpheus_config::launcher::source_config::SourceConfig;

/// What one open's sources gave: the sources as configured at that open (an entry's `source`
/// indexes them: their `run` and name), then every entry in launcher.toml's order, then the
/// source's own.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entries {
    pub sources: Vec<SourceConfig>,
    pub items: Vec<SourceEntry>,
}
