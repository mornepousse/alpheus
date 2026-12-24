//! Remembered targets put back on the heads there are now: which screen is which head, and its mode
//! found again.

use super::Kept;
use crate::model::head::Head;
use crate::model::head_mode::HeadMode;
use crate::model::target::{KEEP, Target, targets};

/// The head as it is now, by the model's own rule (`KEEP` for an unknown
/// mode, sanitised scale and transform).
pub(super) fn now_target(h: &Head) -> Target {
    targets(std::slice::from_ref(h), &[]).ok().and_then(|mut t| t.pop()).unwrap_or_else(|| Target { name: h.name.clone(), state: None })
}

/// Which kept screen each head is, by identity; among twins, the one that
/// was on the same connector first (as profiles match them).
pub(super) fn assign<'k>(heads: &[Head], kept: &'k [Kept]) -> Vec<Option<&'k Kept>> {
    let ids: Vec<String> = heads.iter().map(Head::identity).collect();
    let mut on = vec![None; heads.len()];
    let mut used = vec![false; kept.len()];
    for same_connector in [true, false] {
        for (i, h) in heads.iter().enumerate() {
            if on[i].is_some() {
                continue;
            }
            let pick = (0..kept.len()).find(|&j| !used[j] && kept[j].identity == ids[i] && (!same_connector || kept[j].name == h.name));
            if let Some(j) = pick {
                used[j] = true;
                on[i] = Some(&kept[j]);
            }
        }
    }
    on
}

/// `k` on head `h`: its mode index found again by size and rate (the
/// current one first); `None` when `h` no longer has that mode.
pub(super) fn place(h: &Head, k: &Kept) -> Option<Target> {
    let state = match (k.state, k.mode) {
        (None, _) => None,
        (Some(s), None) => Some((KEEP, s.1, s.2, s.3, s.4)),
        (Some(s), Some(mode)) => {
            let same = |m: &HeadMode| (m.width, m.height, m.mhz) == mode;
            let i = h.current.filter(|&c| h.modes.get(c).is_some_and(same)).or_else(|| h.modes.iter().position(same))?;
            Some((i, s.1, s.2, s.3, s.4))
        }
    };
    Some(Target { name: h.name.clone(), state })
}
