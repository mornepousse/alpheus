//! The pending call's slot: what its end and a newer call do to it.

use crate::features::launcher::show::ShowRun;
use alpheus_common::exec::executor::Executor;
use smithay_client_toolkit::reexports::calloop::{LoopHandle, PostAction};

/// `ended` on the slot: a finished call leaves it (the loop removes the watch on our answer, so it
/// is never removed again), a running one stays.
pub(super) fn settle(slot: &mut Option<ShowRun>, exec: &dyn Executor) -> PostAction {
    let Some(mut run) = slot.take() else { return PostAction::Remove };
    if run.ended(exec) {
        run.watch = None;
        return PostAction::Remove;
    }
    *slot = Some(run);
    PostAction::Continue
}

/// `drop_pending` on the slot and the loop (the loop's data is any: the tests run one of `()`).
pub(super) fn cancel<D>(slot: &mut Option<ShowRun>, handle: Option<&LoopHandle<'_, D>>) {
    if let Some(run) = slot.take()
        && let (Some(handle), Some(token)) = (handle, run.watch)
    {
        handle.remove(token);
    }
}
