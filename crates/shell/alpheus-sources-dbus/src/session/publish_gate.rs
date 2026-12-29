//! What lets a session publish or read a panel again: a changed state, a tap that spoke, a reopened panel.

use crate::session::system_state::SystemState;
use alpheus_sources::panel_scope::PanelScope;
use std::io;

/// Calls `publish` only when `s` differs from the last state actually published: a signal that
/// passed `relevant`'s allowlist can still leave every field `session` tracks unchanged (two
/// different allowed properties parsing to the same `SystemState`, a duplicate signal…), and
/// publishing it anyway would reach the bar's channel, and cost a redraw, for nothing. `last`
/// starts at `None`, which no real `SystemState` equals, so the very first call always publishes —
/// the bar must leave "…" (Waiting) even when every domain reads as absent.
///
/// Returns what `publish` returned, or `true` (nothing to report) when skipped; `last` is only
/// updated on an actual, accepted publish.
pub(super) fn publish_if_changed(last: &mut Option<SystemState>, s: &SystemState, publish: &mut dyn FnMut(SystemState) -> bool) -> bool {
    if last.as_ref() == Some(s) {
        return true;
    }
    let ok = publish(s.clone());
    if ok {
        *last = Some(s.clone());
    }
    ok
}

/// What a tap asks (`Tap::snapshot`), read through `rescope`; `open` the open last read for. A close
/// and a reopen read as one poke (the scope unchanged) are still a new open: closed first, so
/// everything is read again; its state tagged with the new open, and so published even when it reads
/// the same. A reader still at its default reads nothing when closed.
pub(super) fn asked<T>(
    (scope, now): (PanelScope, u64),
    open: &mut u64,
    mut rescope: impl FnMut(PanelScope) -> io::Result<Option<T>>,
) -> io::Result<Option<T>> {
    let reopened = now != *open && scope != PanelScope::Closed;
    *open = now;
    if reopened { rescope(PanelScope::Closed).and_then(|_| rescope(scope)) } else { rescope(scope) }
}

/// Whether a tap's (scope, opens) differs from what was last read for it, which then catches up.
pub(super) fn spoke(now: (PanelScope, u64), seen: &mut (PanelScope, u64)) -> bool {
    std::mem::replace(seen, now) != now
}
