//! What may be asked of the host.

use super::*;

/// What may be asked: a popup, with its body, or an overlay (which its owner then opens itself,
/// answered `Opened` once what it excludes is closed).
pub(crate) enum OpenAsk {
    Popup(PopupAsk),
    #[cfg_attr(not(test), expect(dead_code, reason = "the launcher asks it with its migration (P2)"))]
    Overlay(OverlayKind),
}

impl OpenAsk {
    pub(crate) fn asked(&self) -> Asked {
        match self {
            OpenAsk::Popup(p) => Asked::Popup(p.kind()),
            OpenAsk::Overlay(o) => Asked::Overlay(*o),
        }
    }
}
