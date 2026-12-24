//! The refresh: the steps of the host run through an `Applier`, every owner call guarded.

use super::step::Step;
use super::*;
use crate::shell::guard::guarded;
use alpheus_base::log::write as log;

/// What the root does for each step. The owners' own calls sit behind it; a close, the one step that
/// runs several of them, is guarded here.
pub(crate) trait Applier {
    fn host(&mut self) -> &mut Host;
    /// What is shown, read from the owners.
    fn facts(&self) -> Facts;
    /// The fallible parts of opening `host().current()`: tears nothing down.
    fn prepare(&mut self) -> Result<(), Refusal>;
    /// Flush the owner, drop its surface, tell it `closed`: in that order, nothing left behind.
    fn close(&mut self, target: Shown, why: Why);
    /// After a panic in `close`: the owner is dropped by its own fail path, never called again.
    fn fail(&mut self, target: Shown);
    /// Lets go of what `prepare` made, for an ask that will not open (a pass cut by the step bound).
    fn unprepare(&mut self) {}
    /// The surface of `host().current()`, from what `prepare` made.
    fn open(&mut self) -> Result<(), Refusal>;
    fn keyboard(&mut self, wanted: bool);
    fn paint(&mut self, rows: Boxed);
}

/// Runs the host's steps until it is settled or `MAX_STEPS` is reached (then the ask waiting is
/// refused, `Bound`, and nothing more opens or paints).
// Cold: only a pass that asked or changed a surface gets here (`settle`).
#[cold]
pub(crate) fn refresh(a: &mut impl Applier) {
    for _ in 0..MAX_STEPS {
        let facts = a.facts();
        let Some(mut step) = a.host().next_step(&facts) else { return };
        let done = run(a, &mut step);
        a.host().settled(&step, done);
    }
    let facts = a.facts();
    let Some(first) = a.host().next_step(&facts) else { return };
    log("host: step bound");
    a.host().abandon();
    a.unprepare();
    // Only closes and releases still run, so a grab is never left behind.
    let mut step = Some(first);
    for _ in 0..MAX_STEPS {
        let Some(mut s) = step.take() else { break };
        if matches!(s, Step::Close { .. } | Step::Keyboard(false)) {
            let done = run(a, &mut s);
            a.host().settled(&s, done);
        }
        let facts = a.facts();
        step = a.host().next_step(&facts);
    }
    debug_assert!(false, "the host did not settle");
}

/// `refresh`, then `route` hands the answers to their owners and returns the ones nobody reads at
/// once; while the owners left new asks or changed what is shown, again, `MAX_ROUNDS` rounds at
/// most. The answers no owner reads, all rounds. Nothing asked or changed (`Host::touch`): returns at
/// once, touching neither the facts nor the steps.
pub(crate) fn settle<A: Applier>(a: &mut A, mut route: impl FnMut(&mut A) -> Vec<Answer>) -> Vec<Answer> {
    let mut rest = Vec::new();
    for _ in 0..MAX_ROUNDS {
        // Not dirty is rest, unless an owner changed who wants the keyboard without `touch`.
        let facts = a.facts();
        if !a.host().take_dirty() && !a.host().keyboard_stale(&facts) {
            break;
        }
        refresh(a);
        a.host().calm();
        rest.extend(route(a));
    }
    rest
}

/// One step, every owner call guarded. A close that panics is that owner's fail path and the pass
/// goes on; a `Prepare` that panics refuses the ask (nothing was torn down); an `Open` that panics
/// refuses it too and drops what it may have half made; a keyboard or a paint that panics costs
/// that step only.
fn run(a: &mut impl Applier, step: &mut Step) -> Result<(), Refusal> {
    match step {
        Step::Prepare => guarded("host prepare", || a.prepare()).unwrap_or(Err(Refusal::Unavailable)),
        Step::Close { target, why } => {
            let (target, why) = (*target, *why);
            if guarded("host close", || a.close(target, why)).is_none() {
                a.fail(target);
            }
            Ok(())
        }
        Step::Open => guarded("host open", || a.open()).unwrap_or_else(|| {
            if matches!(a.host().current(), Some(OpenAsk::Popup(_))) {
                a.fail(Shown::Popup);
            }
            Err(Refusal::Failed)
        }),
        Step::Keyboard(wanted) => {
            let wanted = *wanted;
            let _ = guarded("host keyboard", || a.keyboard(wanted));
            Ok(())
        }
        Step::Paint(rows) => {
            let rows = std::mem::take(rows);
            let _ = guarded("host paint", || a.paint(rows));
            Ok(())
        }
    }
}
