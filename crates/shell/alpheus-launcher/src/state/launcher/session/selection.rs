//! The selection and the visible page: moving it, stepping it, reading it.

use crate::state::launcher::*;

impl Launcher {
    /// The positions of the characters the query matched in the name of result `index`, when it
    /// is on the visible page (`refresh_marks`); none elsewhere.
    pub fn row_marks(&self, index: usize) -> &[u32] {
        index.checked_sub(self.marks_top).and_then(|i| self.marks.get(i)).map_or(&[], Vec::as_slice)
    }

    /// Rows the view shows (PageUp/PageDown step, `top` clamping).
    pub fn set_list_rows(&mut self, rows: usize) {
        self.list_rows = rows.max(1);
        self.keep_visible();
    }

    /// Arrow keys, PageUp/PageDown, Home/End and the wheel (`scroll`) all land here: the only
    /// keys that set `moved` (2026-10-05), and only when the selection actually changes —
    /// an empty list, or a clamped move at an edge (already the top or bottom result), leaves
    /// `moved` untouched. Every result can be selected: `list::step` is a plain clamp here (no
    /// wrap).
    pub(in crate::state::launcher) fn move_by(&mut self, delta: i32) -> Outcome {
        if self.results.is_empty() {
            return Outcome::Nothing;
        }
        // The kill list with nothing selected: the first move selects the row the highlight was at.
        if self.proc_lost {
            self.proc_lost = false;
            self.moved = true;
            return Outcome::Redraw;
        }
        let to = list::step(self.selected, delta, self.results.len(), |_| true);
        if to == self.selected {
            return Outcome::Nothing;
        }
        self.moved = true;
        self.selected = to;
        self.card_pick = None;
        self.keep_visible();
        Outcome::Redraw
    }

    /// The switcher's Tab: moves the selection by `by`, wrapping around the results (unlike
    /// `move_by`, which clamps).
    pub fn step(&mut self, by: i32) -> Outcome {
        let n = i64::try_from(self.results.len()).unwrap_or(i64::MAX);
        if n == 0 {
            return Outcome::Nothing;
        }
        let to = (i64::try_from(self.selected).unwrap_or(0) + i64::from(by)).rem_euclid(n);
        let to = usize::try_from(to).unwrap_or(0);
        if to == self.selected {
            return Outcome::Nothing;
        }
        self.moved = true;
        self.selected = to;
        self.card_pick = None;
        self.keep_visible();
        Outcome::Redraw
    }

    pub(in crate::state::launcher) fn app_has_actions(&self, index: usize) -> bool {
        self.catalog.as_ref().and_then(|c| c.apps.get(index)).is_some_and(|e| !e.actions.is_empty())
    }

    pub fn selected_hit(&self) -> Option<Hit> {
        if self.proc_lost {
            return None;
        }
        self.results.get(self.selected).copied()
    }
}
