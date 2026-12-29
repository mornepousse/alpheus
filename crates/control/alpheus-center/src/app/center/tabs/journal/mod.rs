//! The journal view of the Diag tab, as state: the request, the entries held and the follow.
//! It also holds the local text filter and the unit picker.
//!
//! At most 2,000 entries are held (`MAX_ENTRIES`, the oldest dropped first). A read is a
//! `Request::Diag(DiagRead::Journal(..))` for the worker, one at a time: the view never asks again
//! while one is in flight. Leaving the view or the tab ends the follow, which is only a bounded read
//! each second while the view is open (`POLL`).
//!
//! Never:
//! - run a tool: the worker runs `journalctl`;
//! - keep a child running: there is no resident `journalctl`, so nothing outlives the view;
//! - ask for a read while another is out: a slow read delays the next one, it never stacks;
//! - draw anything: `views/journal.rs` draws the view from this state.
//!
//! See: docs/features/control-center.md.

mod entries;
pub mod held;
mod keys;
pub mod load;
pub mod picker;
mod reads;
pub mod scroll;

use crate::app::center::tabs::journal::held::Held;
use crate::app::center::tabs::journal::load::Load;
use crate::app::center::tabs::journal::picker::Picker;
use crate::app::center::tabs::journal::scroll::Scroll;
use crate::diagnostics::query::JournalQuery;
use std::cell::Cell;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Entries held; the oldest are dropped first.
pub const MAX_ENTRIES: usize = 2000;
/// A follow read is asked this long after the previous one ended.
pub const POLL: Duration = Duration::from_secs(1);
/// How far the wheel moves, in entries.
const WHEEL: usize = 3;

/// A page, until the view has been drawn once and knows its height.
const DEFAULT_PAGE: usize = 10;

/// The journal view: what was asked, what is held, and where the reading stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalView {
    /// What the person asked for; never carries a cursor (a follow read adds one to a copy).
    pub query: JournalQuery,
    pub entries: VecDeque<Held>,
    pub follow: bool,
    pub filter: String,
    pub filter_editing: bool,
    pub picker: Option<Picker>,
    pub scroll: Scroll,
    /// Entries that came while paused.
    pub new_below: usize,
    pub load: Load,
    /// The read that is out, if any: one at a time, and an answer to anything else is stale.
    pub pending: Option<JournalQuery>,
    /// When the last read ended (a follow read is due `POLL` after).
    pub last_poll: Option<Instant>,
    /// None until the once-per-view check answers.
    pub system_readable: Option<bool>,
    /// Wall clock (seconds since the epoch) when the read that is out was sent.
    sent_wall: Option<u64>,
    /// Set by a read that came back empty on an empty view: the next follow read goes from here,
    /// not from the start of the boot.
    since: Option<u64>,
    /// The last follow read was cut short: more entries are waiting, read on the next turn.
    pub more_waiting: bool,
    /// The first read stopped at its size or time limit.
    pub first_cut: bool,
    /// Rows the entries had at the last draw (what a page is).
    pub page: Cell<usize>,
}

impl JournalView {
    /// A view on `query`, following if the preset follows and no time range was asked for.
    pub fn new(query: JournalQuery) -> JournalView {
        JournalView {
            follow: query.preset.follows() && query.since_until.is_none(),
            query,
            entries: VecDeque::new(),
            filter: String::new(),
            filter_editing: false,
            picker: None,
            scroll: Scroll::Tail,
            new_below: 0,
            load: Load::Idle,
            pending: None,
            last_poll: None,
            system_readable: None,
            sent_wall: None,
            since: None,
            more_waiting: false,
            first_cut: false,
            page: Cell::new(DEFAULT_PAGE),
        }
    }
}

/// The wall clock, in seconds since the epoch.
pub(in crate::app) fn wall_secs() -> u64 {
    alpheus_common::local_time::unix_secs()
}

#[cfg(test)]
mod tests;
