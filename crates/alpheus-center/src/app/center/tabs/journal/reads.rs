//! What the journal view asks of the worker and does with its answers: open, tick, reread, take.

use crate::app::center::App;
use crate::app::center::tabs::diagnostics::view::View;
use crate::app::center::tabs::journal::load::Load;
use crate::app::center::tabs::journal::picker::Picker;
use crate::app::center::tabs::journal::{JournalView, POLL, wall_secs};
use crate::backends::diagnostics::journal_read::JournalRead;
use crate::diagnostics::query::JournalQuery;
use crate::run::worker::diag_read::DiagRead;
use crate::run::worker::diag_result::DiagResult;
use crate::run::worker::request::Request;
use crate::state::tab::Tab;
use alpheus_common::backends::result::BResult;
use alpheus_common::diagnostics::query::preset::Preset;
use std::time::Instant;

impl App {
    /// The journal view, if it is the one open.
    pub(super) fn journal_view(&mut self) -> Option<&mut JournalView> {
        match &mut self.diag.view {
            View::Journal(j) => Some(j.as_mut()),
            _ => None,
        }
    }

    /// Opens the journal view on `query`: the first read and the once-per-view check go to the
    /// worker, or the unit picker opens when a service is still to be chosen.
    pub(crate) fn journal_open(&mut self, query: JournalQuery) {
        let choose = query.preset == Preset::ServiceLogs && query.unit.is_none() && query.since_until.is_none();
        let mut view = JournalView::new(query);
        self.requests.push(Request::Diag(DiagRead::JournalReadable));
        if choose {
            view.picker = Some(Picker::new());
            self.requests.push(Request::Diag(DiagRead::ServiceUnits));
        } else {
            let first = JournalQuery { lines: self.config.diagnostics.journal_lines, ..view.query.clone() };
            view.load = Load::Reading;
            view.sent_wall = Some(wall_secs());
            view.pending = Some(first.clone());
            self.requests.push(Request::Diag(DiagRead::Journal(first)));
        }
        self.open_diag_view(View::Journal(Box::new(view)));
    }

    /// A unit or priority change: everything is read again from scratch.
    pub(super) fn journal_reread(&mut self) {
        let lines = self.config.diagnostics.journal_lines;
        let Some(j) = self.journal_view() else { return };
        j.entries.clear();
        j.set_offset(0);
        j.more_waiting = false;
        j.first_cut = false;
        j.load = Load::Reading;
        j.since = None;
        j.sent_wall = Some(wall_secs());
        let q = JournalQuery { lines, after_cursor: None, ..j.query.clone() };
        j.pending = Some(q.clone());
        self.requests.push(Request::Diag(DiagRead::Journal(q)));
    }

    /// The tick: one follow read when the view is open, follow is on, none is out and the last
    /// one ended a second ago. A slow read delays the next, never stacks.
    pub(crate) fn journal_tick(&mut self, now: Instant) {
        if self.tab != Tab::Diagnostics {
            return;
        }
        let lines = self.config.diagnostics.journal_lines;
        let Some(j) = self.journal_view() else { return };
        let due = match j.last_poll {
            Some(ended) => now.duration_since(ended) >= POLL,
            None => false,
        };
        if !j.follow || j.pending.is_some() || j.picker.is_some() || !due || !matches!(j.load, Load::Ready) {
            return;
        }
        // Nothing held yet: no cursor to go on from, so the read goes from the time the last empty
        // one was sent (or from the start, when none has answered yet).
        let cursor = j.last_cursor().map(str::to_string);
        let since = if cursor.is_none() { j.since } else { None };
        j.sent_wall = Some(wall_secs());
        let q = JournalQuery { lines, after_cursor: cursor, since, ..j.query.clone() };
        j.pending = Some(q.clone());
        self.requests.push(Request::Diag(DiagRead::Journal(q)));
    }

    /// An answer of the worker that concerns the journal view is taken here; anything else is
    /// handed back.
    pub(crate) fn journal_try(&mut self, read: &DiagRead, result: DiagResult, now: Instant) -> Option<DiagResult> {
        match (read, result) {
            (DiagRead::Journal(q), DiagResult::Journal(r)) => self.journal_read_done(q, r, now),
            (DiagRead::ServiceUnits, DiagResult::ServiceUnits(r)) => {
                if let Some(j) = self.journal_view()
                    && let Some(p) = j.picker.as_mut()
                {
                    match r {
                        Ok(units) => p.units = Some(units),
                        Err(e) => p.error = Some(e.to_string()),
                    }
                }
            }
            (DiagRead::JournalReadable, DiagResult::JournalReadable(ok)) => {
                if let Some(j) = self.journal_view() {
                    j.system_readable = Some(ok);
                }
            }
            (_, other) => return Some(other),
        }
        None
    }

    /// An answer to a journal read: ignored unless it answers the question still asked; a failure
    /// stops the follow; a first read replaces the entries and a follow read adds to them.
    fn journal_read_done(&mut self, q: &JournalQuery, r: BResult<JournalRead>, now: Instant) {
        let Some(j) = self.journal_view() else { return };
        if j.pending.as_ref() != Some(q) {
            return; // an answer to a question that is no longer asked
        }
        j.pending = None;
        j.last_poll = Some(now);
        match r {
            Err(e) => {
                j.load = Load::Failed(e.to_string());
                // A tool that fails is not asked again every second.
                j.follow = false;
            }
            Ok(read) => {
                if q.after_cursor.is_none() {
                    j.entries.clear();
                    j.set_offset(0);
                    j.push(read.entries);
                    j.first_cut = read.capped || read.timed_out;
                    j.more_waiting = false;
                } else {
                    j.push(read.entries);
                    j.more_waiting = read.capped;
                }
                // Two seconds of overlap: an entry stamped just before the read left may not have
                // been visible to it. Nothing is held then, so nothing can show twice.
                j.since = if j.entries.is_empty() { j.sent_wall.map(|t| t.saturating_sub(2)) } else { None };
                j.load = Load::Ready;
            }
        }
    }
}
