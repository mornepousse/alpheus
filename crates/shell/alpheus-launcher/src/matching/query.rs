//! `Query`, the typed text, the mode and the lists one ranking reads.

use crate::matching::mode::Mode;
use crate::matching::tool_hit_row::ToolHitRow;
use alpheus_compositor::state::toplevel::Toplevel;
use alpheus_config::launcher::source_config::SourceConfig;
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use alpheus_launcher_kit::sources::source_entry::SourceEntry;
use alpheus_launcher_kit::usage::history::History;

pub struct Query<'a> {
    /// Prefix already stripped.
    pub text: &'a str,
    pub mode: Mode,
    pub apps: &'a [DesktopEntry],
    pub commands: &'a [String],
    pub windows: &'a [Toplevel],
    pub lines: &'a [String],
    /// Command-source entries: matched in All only, on a typed query.
    pub entries: &'a [SourceEntry],
    /// Their sources (`SourceEntry::source` indexes it): the names key the frecency.
    pub entry_sources: &'a [SourceConfig],
    /// Tool rows: matched in All on a typed query, and alone in the Tools mode.
    pub tools: &'a [ToolHitRow],
    pub history: &'a History,
    pub now: u64,
}
