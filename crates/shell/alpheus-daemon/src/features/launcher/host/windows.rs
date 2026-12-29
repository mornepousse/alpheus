//! The compositor's windows as the launcher lists them, and when an open launcher takes them.

use alpheus_bar::state::feed::Feed;
use alpheus_compositor::state::toplevel::Toplevel;
use alpheus_launcher::state::launcher::Launcher;
use alpheus_launcher::state::origin::Origin;

/// Only an app launcher (and the switcher) is fed the compositor's windows: the other menus have
/// nothing to rank them against.
pub(crate) fn feeds_windows(open: Option<&Launcher>) -> bool {
    open.is_some_and(|m| m.origin == Origin::Apps || m.is_switcher())
}

/// Whether `Launcher::set_windows` is worth calling: it rebuilds the
/// ranker's per-window facts and refilters, so a feed that would deliver the
/// same list already fed (`current`) is skipped rather than paid for again.
pub(crate) fn windows_changed(current: &[Toplevel], new: &[Toplevel]) -> bool {
    current != new
}

/// The compositor's windows as the launcher lists them: none until the feed is ready.
pub(super) fn toplevels(compositor: &Feed<alpheus_compositor::state::compositor_state::CompositorState>) -> Vec<Toplevel> {
    match compositor {
        Feed::Ready(c) => c.toplevels.clone(),
        _ => Vec::new(),
    }
}

/// Gives `windows` to `model` when they differ from the ones it has (`windows_changed`: setting them
/// re-ranks); says whether it did.
pub(super) fn adopt_windows(model: &mut Launcher, windows: Vec<Toplevel>) -> bool {
    if !windows_changed(&model.windows, &windows) {
        return false; // unchanged since the last feed
    }
    model.set_windows(windows);
    true
}
