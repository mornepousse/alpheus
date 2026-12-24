//! `Mail`, what the other threads send the event loop through its one channel.

use alpheus_bar::state::msg::Msg;
use alpheus_launcher::tools::{Counts, StateJob};
use alpheus_launcher_kit::scan::Catalog;
use alpheus_launcher_kit::sources::Entries;

/// Mail received by the loop from the other threads. One is moved once per event: the bar's
/// messages (the sound state with the open panel's headset among them) outweigh the rest.
#[allow(clippy::large_enum_variant)]
pub enum Mail {
    Bar(Msg),
    /// A finished scan: adopted by the open launcher if `generation` is its own, OR if it has no
    /// catalog of its own yet — a reopen racing a still-running scan
    /// (`scan::catalog_is_current`); otherwise it is a stale scan, from a launcher already closed
    /// or already fed, and is ignored. The generation alone is not the rule: it decides the common
    /// case only.
    Catalog {
        generation: u64,
        catalog: Catalog,
    },
    /// A finished source run, the same open's second delivery: adopted under the catalog's rule on an app launcher only.
    Entries {
        generation: u64,
        entries: Entries,
    },
    Files(u64, Vec<alpheus_launcher_kit::files::RecentFile>), // the recent files: `host::launcher_files`
    Preview(alpheus_launcher::files::preview::loaded::Loaded), // Quick Look's loader: `host::launcher_scan_mail`
    /// One entry's `state`, read for the open Tools menu: adopted by the open
    /// launcher with this generation only.
    ToolState {
        generation: u64,
        entry: usize,
        state: Option<bool>,
    },
    /// The states read is over: the entries it did not read (a waiting choices read stopped it), and
    /// the reader's slot is free.
    ToolStatesDone {
        generation: u64,
        unread: Vec<StateJob>,
        counts: Counts,
    },
    /// A `choices_cmd`'s lines: adopted only by the open launcher whose generation and `token` match;
    /// the reader's slot is free either way.
    ToolChoices {
        generation: u64,
        token: u64,
        entry: usize,
        lines: Vec<String>,
        failed: bool,
    },
    /// A Shield worker's report.
    Shield(alpheus_shield::shield::ShieldMail),
    /// A capture's frame, or the worker's ending.
    Capture(crate::features::captures::CaptureMail),
    Wallpaper(crate::features::wallpaper::app::WallpaperMail),
    Stop,
}
