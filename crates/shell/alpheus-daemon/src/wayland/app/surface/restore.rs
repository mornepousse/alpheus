//! Which outputs the bar is restored on after the compositor closed its surface, and how `--bar`
//! toggles the bar surfaces' visibility.
//!
//! These are pure decisions over the outputs still known, generic so they are tested without a
//! Wayland connection.
//!
//! See: docs/ARCHITECTURE.md.

use alpheus_ipc::launcher_ipc::verbs::bar::BarVerb;

/// What a `--bar` verb changes: `Some(true)` to hide every bar surface, `Some(false)` to show
/// them again, `None` when the bar is already in that state.
pub(in crate::wayland) fn bar_visibility_change(hidden: bool, verb: BarVerb) -> Option<bool> {
    let next = match verb {
        BarVerb::Toggle => !hidden,
        BarVerb::Show => false,
        BarVerb::Hide => true,
    };
    (next != hidden).then_some(next)
}

/// Should the bar be restored on `output` after the compositor closed its
/// surface (`LayerShellHandler::closed`)? Yes if this output is still among
/// `known`: some compositors close the SURFACE without ever destroying the
/// OUTPUT (`output_destroyed`), expecting it to be restored — unlike a real
/// unplugging, where both happen. Generic over `T: PartialEq` rather than
/// over `wl_output::WlOutput` directly: a `wl_output::WlOutput` cannot be
/// instantiated outside a real connection, so this form stays testable
/// without Wayland.
pub(in crate::wayland) fn should_restore<T: PartialEq>(output: &T, known: impl Iterator<Item = T>) -> bool {
    known.into_iter().any(|s| s == *output)
}

/// Bounded variant of `should_restore`: refuses to restore the SAME output a
/// second time as long as the first restore hasn't received its first
/// `configure` (it is then in `pending`). Without this bound, a compositor
/// that closed the surface in a loop (a bug, a protocol violation) would
/// restore it endlessly — `place`/`remove` on every `closed`, never a
/// `configure` in between to settle things down.
pub(in crate::wayland) fn should_restore_once<T: PartialEq>(output: &T, pending: &[T], known: impl Iterator<Item = T>) -> bool {
    !pending.iter().any(|s| s == output) && should_restore(output, known)
}

/// Which of the outputs marked for restoration (`closed` events handled
/// during the batch `loop.dispatch()` just processed) should actually be
/// restored now, once the WHOLE batch has been dispatched. Called once from
/// the after-dispatch step, never from inside `closed` itself.
///
/// This is what fixes the hot-plug race: a compositor can send a surface's
/// `closed` (the output still listed, so `closed` alone looks worth
/// restoring) and the matching `output_destroyed` (the output really gone)
/// as two events of the SAME batch, in that order. Deciding inside `closed`
/// sees the output as still known — it hasn't been removed yet — and
/// restores it, only for `output_destroyed` to tear it straight back down:
/// an extra remove+place pair that serves no purpose. Deferring the
/// decision to here, after the whole batch (hence any paired
/// `output_destroyed`) has been processed, sees the true end state: `known`
/// no longer lists it, so it is correctly left alone.
pub(in crate::wayland) fn pending_restores<T: PartialEq + Clone>(pending: &[T], known: impl Iterator<Item = T>) -> Vec<T> {
    let known: Vec<T> = known.collect();
    pending.iter().filter(|o| known.contains(o)).cloned().collect()
}
