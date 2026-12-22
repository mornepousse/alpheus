//! What an ask is for, what the host can close and in what vocabulary, and its answer: the small types
//! of the host's protocol.

use super::*;

/// The surfaces that take the screen alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OverlayKind {
    Launcher,
    Notes,
    Select,
    Pick,
}

/// What an ask is for, in an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    Popup(PopupKind),
    Overlay(OverlayKind),
}

/// A surface the host can close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    Popup,
    Overlay(OverlayKind),
}

/// The reason of a close, in the owner's own vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Why {
    Popup(PopupClose),
    Overlay(CloseReason),
}

/// The one answer to an ask.
pub(crate) enum Answer {
    Opened(Asked),
    /// A popup's body comes back (an overlay has none): the owner drops it or reuses it.
    Refused {
        asked: Asked,
        why: Refusal,
        #[cfg_attr(not(test), expect(dead_code, reason = "the owners drop the body of a refusal; the tests read it"))]
        body: Option<PopupBody>,
    },
}
