//! `Closes`, what the compositor closing the bubbles' surface leaves behind: one reopen per stack.

use crate::features::notify::bubbles::BubbleBox;

/// What the compositor closing the bubbles' surface leaves behind.
///
/// The surface is opened again once per stack; closed again for that same stack, it stays closed
/// until the stack changes. Never a create/close loop. A close followed, in the same dispatch batch,
/// by an output going is that output's loss (an unplug), not the compositor's choice: it reopens
/// without spending the stack's one reopen.
#[derive(Debug, Default)]
pub(crate) struct Closes {
    reopened: Option<Vec<(u32, u32)>>,
    held: Option<Vec<(u32, u32)>>,
    /// A close waiting for the batch's end: the stack it showed, and whether an output went since.
    pending: Option<(Vec<(u32, u32)>, bool)>,
}

/// The stack's (id, revision) pairs: what a compositor `closed` is remembered by. A replaced
/// notification has a new revision, so it counts as another stack.
pub(super) fn keys(stack: &[BubbleBox]) -> Vec<(u32, u32)> {
    stack.iter().map(|b| (b.id, b.revision)).collect()
}

impl Closes {
    /// The compositor closed the surface while `keys` showed: decided by `settle` once the batch is
    /// over (an output may go in it).
    pub(crate) fn closed(&mut self, keys: Vec<(u32, u32)>) {
        self.pending = Some((keys, false));
    }

    /// An output went in this batch: a pending close was its loss.
    pub(crate) fn output_lost(&mut self) {
        if let Some((_, lost)) = self.pending.as_mut() {
            *lost = true;
        }
    }

    /// The pending close decided: Some(true), open it again (an output's loss, or the first close
    /// for this stack); Some(false), leave it closed; None, no close pending.
    pub(crate) fn settle(&mut self) -> Option<bool> {
        let (keys, lost) = self.pending.take()?;
        if lost {
            return Some(true);
        }
        if self.reopened.as_ref() == Some(&keys) {
            self.held = Some(keys);
            Some(false)
        } else {
            self.reopened = Some(keys);
            Some(true)
        }
    }

    /// Whether a surface may be created for `keys`: never for the stack the compositor closed twice.
    pub(crate) fn may_open(&mut self, keys: &[(u32, u32)]) -> bool {
        if self.held.as_deref() == Some(keys) {
            return false;
        }
        self.held = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A close, then the batch over: Some(reopen).
    fn close(c: &mut Closes, keys: &[(u32, u32)]) -> Option<bool> {
        c.closed(keys.to_vec());
        c.settle()
    }

    #[test]
    fn a_compositor_close_reopens_once_per_stack() {
        let mut c = Closes::default();
        let (a, b) = (vec![(1, 1)], vec![(1, 1), (2, 1)]);
        assert!(c.may_open(&a));
        assert_eq!(close(&mut c, &a), Some(true), "the first close: open it again");
        assert!(c.may_open(&a));
        assert_eq!(close(&mut c, &a), Some(false), "closed again for the same stack: leave it");
        assert!(!c.may_open(&a), "not until the stack changes");
        assert!(c.may_open(&b), "a new stack opens");
        assert!(c.may_open(&a), "and the hold is gone");
        assert_eq!(close(&mut c, &b), Some(true), "another stack: reopened once too");
        assert_eq!(c.settle(), None, "settled once");
    }

    /// A close followed by an output going, in the same batch, is the output's loss (an unplug):
    /// reopened, and never counted as the stack's one reopen, however many unplugs.
    #[test]
    fn a_close_from_an_unplug_is_not_the_stacks_one_reopen() {
        let mut c = Closes::default();
        let a = vec![(1, 1)];
        c.output_lost();
        assert_eq!(c.settle(), None, "an output gone with nothing closed: nothing to settle");
        for _ in 0..3 {
            c.closed(a.clone());
            c.output_lost();
            assert_eq!(c.settle(), Some(true), "an unplug: open it again");
            assert!(c.may_open(&a));
        }
        assert_eq!(close(&mut c, &a), Some(true), "the compositor's own first close still reopens");
        assert_eq!(close(&mut c, &a), Some(false), "its second leaves it closed");
    }
}
