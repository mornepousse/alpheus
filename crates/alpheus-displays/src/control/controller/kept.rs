//! The heads as targets and the targets as `Kept` screens: remembered, found again, compared.

use super::place::{assign, now_target, place};
use super::{Controller, Kept};
use crate::model::target::{Target, is_noop};
use alpheus_common::displays::wire::trial_end::TrialEnd;

impl Controller {
    /// Every head as it is now.
    pub(super) fn current(&self) -> Vec<Target> {
        self.heads.iter().map(now_target).collect()
    }

    /// `targets` (named after the current heads) with their screens.
    pub(super) fn remember(&self, targets: Vec<Target>) -> Vec<Kept> {
        targets
            .into_iter()
            .filter_map(|t| {
                let h = self.heads.iter().find(|h| h.name == t.name)?;
                let mode = t.state.and_then(|s| h.modes.get(s.0)).map(|m| (m.width, m.height, m.mhz));
                Some(Kept { identity: h.identity(), name: t.name, mode, state: t.state })
            })
            .collect()
    }

    /// `kept` on the heads there are now: each screen where it now is, its
    /// mode found again by size and rate; a screen gone is dropped and a
    /// head nothing names (or whose mode is gone) stays as it is.
    pub(super) fn placed(&self, kept: &[Kept]) -> Vec<Target> {
        let on = assign(&self.heads, kept);
        self.heads.iter().zip(on).map(|(h, k)| k.and_then(|k| place(h, k)).unwrap_or_else(|| now_target(h))).collect()
    }

    /// A screen of `kept` is on no head any more.
    pub(super) fn lost(&self, kept: &[Kept]) -> bool {
        assign(&self.heads, kept).iter().flatten().count() < kept.len()
    }

    /// Whether the screens named in `kept` are in that state.
    pub(super) fn shows(&self, kept: &[Kept]) -> bool {
        let on = assign(&self.heads, kept);
        on.iter().flatten().count() == kept.len()
            && self
                .heads
                .iter()
                .zip(on)
                .all(|(h, k)| k.is_none_or(|k| place(h, k).is_some_and(|t| is_noop(std::slice::from_ref(h), std::slice::from_ref(&t)))))
    }

    pub(super) fn end(&mut self, how: TrialEnd) {
        self.ended = Some(how);
        // A user's change: the cap may lower a restored mode once more.
        self.lowered.clear();
    }
}
