//! The steps of the timer itself: an end that is due, applied once before any change.
//! The end is also seen when the popup closes.

use crate::focus::change::Change;
use crate::focus::end::End;
use crate::focus::lengths::Lengths;
use crate::focus::timer::Timer as Model;

/// The change to make when the popup closes: `Seen` if the timer reads `done`, else none.
///
/// An end the popup showed is seen by the time it closes: the chip must not say `done` about
/// something the popup already said. See docs/decisions.md, "`done` is cleared by looking, and is
/// never saved".
pub fn seen_at_close(m: &Model) -> Option<Change> {
    matches!(m, Model::Idle { done: true }).then_some(Change::Seen)
}

/// The pure step the clock check takes: the timer once its end has passed (one end, never two),
/// what ended, and whether the state file must be written (it must, whenever something ended).
pub fn step(model: Model, l: &Lengths, now: u64) -> (Model, Option<End>, bool) {
    let (next, end) = model.due(l, now);
    (next, end, end.is_some())
}

/// A change at `now`, with an end that is already due applied first. Returns the timer after that
/// end, what ended, and the timer after the change.
///
/// This order matters: after a laptop resumes, a click on Pause or an Add must not pause or
/// extend a timer that has already ended. The end comes first, so the change finds nothing to act
/// on.
pub fn change_step(model: Model, c: Change, l: &Lengths, now: u64) -> (Model, Option<End>, Model) {
    let (due, end, _) = step(model, l, now);
    (due, end, due.apply(c, l, now))
}
