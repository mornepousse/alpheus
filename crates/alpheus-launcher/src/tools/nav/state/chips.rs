//! `ToolsState`'s chips: the fixed choices an entry's row shows in the panel's search, and the one picked.

use crate::tools::catalog::choices::Choices;
use crate::tools::nav::ToolsState;

impl ToolsState {
    /// The fixed choices `entry`'s row shows as chips in the panel's search: none for an entry
    /// without them (a `choices_cmd` one keeps its level).
    pub fn chips(&self, entry: usize) -> Option<&[String]> {
        match self.catalog.entries.get(entry).map(|e| &e.choices) {
            Some(Choices::Fixed(list)) if !list.is_empty() => Some(list),
            _ => None,
        }
    }

    /// The chip picked on `entry`'s row in the panel's search, if one is: none is picked until ←/→
    /// or a query that matches a choice's text picks it (Enter never runs a choice the user did
    /// not pick).
    pub fn chip(&self, entry: usize) -> Option<usize> {
        let list = self.chips(entry)?;
        self.picked.get(entry).copied().flatten().filter(|&k| k < list.len())
    }

    /// No chip picked on any row, but those `matched` names (entry, choice): what a new query picks.
    pub fn pick_chips(&mut self, matched: &[(usize, usize)]) {
        self.picked.clear();
        self.picked.resize(self.catalog.entries.len(), None);
        for &(e, k) in matched {
            if let Some(slot) = self.picked.get_mut(e) {
                *slot = Some(k);
            }
        }
    }

    /// Picks the chip `step` places from `entry`'s picked one, stopping at the first and the last;
    /// with none picked, → (a positive step) picks the first and ← nothing. False when it did not
    /// move (no chips, already at that end, or ← with none picked).
    pub fn step_chip(&mut self, entry: usize, step: i32) -> bool {
        let Some(n) = self.chips(entry).map(<[String]>::len) else { return false };
        let to = match self.chip(entry) {
            None if step > 0 => 0,
            None => return false,
            Some(at) => {
                let to = usize::try_from(i64::try_from(at).unwrap_or(0) + i64::from(step)).unwrap_or(0).min(n.saturating_sub(1));
                if to == at {
                    return false;
                }
                to
            }
        };
        if self.picked.len() < self.catalog.entries.len() {
            self.picked.resize(self.catalog.entries.len(), None);
        }
        if let Some(slot) = self.picked.get_mut(entry) {
            *slot = Some(to);
        }
        true
    }

    /// Picks chip `k` on `entry`'s row (a click on it): false when it has no such chip or it is
    /// already the picked one.
    pub fn pick_chip(&mut self, entry: usize, k: usize) -> bool {
        if self.chips(entry).is_none_or(|list| k >= list.len()) || self.chip(entry) == Some(k) {
            return false;
        }
        if self.picked.len() < self.catalog.entries.len() {
            self.picked.resize(self.catalog.entries.len(), None);
        }
        if let Some(slot) = self.picked.get_mut(entry) {
            *slot = Some(k);
        }
        true
    }
}
