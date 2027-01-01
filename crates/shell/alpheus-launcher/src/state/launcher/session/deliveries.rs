//! What the host delivers after the open (catalog, windows, entries, clips), the selection kept.

use crate::state::launcher::*;

impl Launcher {
    /// The history's rows for All's `"` prefix (the open's snapshot): refilters, keeping the
    /// selection by identity like `set_entries`. The old rows are wiped as they drop.
    pub fn set_clips(&mut self, rows: Vec<ClipRow>) {
        let kept = self.selected_hit().and_then(|h| self.identity(h.source));
        self.clips = rows;
        self.refilter_keeping(kept);
    }

    /// Refilters; keeps the selection on the same item if it is still present (by identity,
    /// not by its old index — see `identity`), else 0.
    pub fn set_catalog(&mut self, catalog: Catalog) {
        let kept = self.selected_hit().and_then(|h| self.identity(h.source));
        self.catalog = Some(catalog);
        self.ranker.forget();
        self.refilter_keeping(kept);
    }

    pub fn set_windows(&mut self, windows: Vec<Toplevel>) {
        let kept = self.selected_hit().and_then(|h| self.identity(h.source));
        self.windows = windows;
        self.ranker.forget_windows();
        self.refilter_keeping(kept);
    }

    /// The sources' entries, the open's second delivery: refilters, keeping the
    /// selection by identity like `set_catalog` (back on top unless the user moved).
    pub fn set_entries(&mut self, entries: Entries) {
        let kept = self.selected_hit().and_then(|h| self.identity(h.source));
        self.entries = Some(entries);
        self.ranker.forget();
        self.refilter_keeping(kept);
    }

    /// Whether the `"` prefix is claimed: the history is on and a protocol bound.
    pub fn clipboard_claimed(&self) -> bool {
        self.clipboard == Some(Clip::Ready)
    }

    /// The clipboard history at a Mod+Space open: its rows taken when it is available (`rows` is
    /// called only then).
    pub fn claim_clipboard(&mut self, state: Clip, rows: impl FnOnce() -> Vec<ClipRow>) {
        self.clipboard = Some(state);
        if state == Clip::Ready {
            self.set_clips(rows());
        }
    }

    /// Whether the `;` prefix is claimed: at least one snippet loaded from `snippets.toml`.
    pub fn snippets_claimed(&self) -> bool {
        !self.snippets.is_empty()
    }

    /// User snippets loaded at a Mod+Space open; refilters keeping the selection by identity.
    pub fn set_snippets(&mut self, snippets: Vec<Snippet>) {
        let kept = self.selected_hit().and_then(|h| self.identity(h.source));
        self.snippets = snippets;
        self.refilter_keeping(kept);
    }
}
