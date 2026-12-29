//! `BubbleClick`, what a left click on a bubble does.

use crate::notify::{center::Center, entry::Entry};

/// The action a left click on a bubble (or Enter in the panel) runs.
pub const DEFAULT_ACTION: &str = "default";

/// What a left click on a bubble does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleClick {
    /// `ActionInvoked("default")`, then closed (dismissed) unless the notification is resident.
    Invoke { resident: bool },
    /// No `default` action: the click only dismisses.
    Dismiss,
    /// Replaced, expired or closed since it was drawn: a late click does nothing.
    Stale,
}

impl BubbleClick {
    /// Whether the click ran the `default` action (what a feature that answers it, as the portal's
    /// bubble does, must wait for: a late or action-less click answers nothing).
    pub fn invokes(self) -> bool {
        matches!(self, BubbleClick::Invoke { .. })
    }
}

/// Notification `id`, live (shown, waiting or hidden by do-not-disturb; transient ones included) or
/// in the history.
pub fn find(center: &Center, id: u32) -> Option<&Entry> {
    center.entry(id)
}

/// The left click's rule for the bubble drawn as (`entry`'s id, `revision`).
pub fn activation(entry: Option<&Entry>, revision: u32) -> BubbleClick {
    match entry {
        Some(e) if e.live && e.revision == revision => {
            if e.actions.iter().any(|a| a.key == DEFAULT_ACTION) {
                BubbleClick::Invoke { resident: e.resident }
            } else {
                BubbleClick::Dismiss
            }
        }
        _ => BubbleClick::Stale,
    }
}
