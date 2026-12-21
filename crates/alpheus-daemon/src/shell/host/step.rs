//! The host's steps: what `next_step` yields over the facts and the asks, and what `settled` does
//! with how each went.

use super::*;

/// One thing for the applier to do. An ask to open is `Prepare`, the `Close`s it needs, `Open`;
/// then the keyboard's request and the paint, which follow the facts.
#[derive(Debug, PartialEq)]
pub(crate) enum Step {
    /// Every fallible part of opening the ask being applied, with nothing torn down.
    Prepare,
    /// The owner's flush, the drop, the owner's `closed`, in that order.
    Close { target: Shown, why: Why },
    /// The surface of the ask being applied, from what `Prepare` made.
    Open,
    /// Whether the keyboard is wanted, when that changed.
    Keyboard(bool),
    /// The rows of the pass, once.
    Paint(Boxed),
}

impl Host {
    /// The next step, from the facts now and the asks; None when the pass is settled.
    pub(crate) fn next_step(&mut self, _facts: &Facts) -> Option<Step> {
        todo!("the step machine")
    }

    /// How a step went: `Err` refuses the ask being applied (`Prepare`, `Open`).
    pub(crate) fn settled(&mut self, _step: &Step, _done: Result<(), Refusal>) {
        todo!("the step machine")
    }
}
