//! What may be asked of the host.

use super::kind::popup_kind;
use super::popup_ask::PopupAsk;
use super::types::Asked;
use super::*;

/// What may be asked: a popup, with its body, or an overlay (which its owner then opens itself,
/// answered `Opened` once what it excludes is closed).
pub(crate) enum OpenAsk {
    Popup(PopupAsk),
    Overlay(OverlayKind),
}

impl OpenAsk {
    pub(crate) fn asked(&self) -> Asked {
        match self {
            OpenAsk::Popup(p) => Asked::Popup(p.kind()),
            OpenAsk::Overlay(o) => Asked::Overlay(*o),
        }
    }

    /// The ask of a popup: its kind from the body, its size and first paint from `rows`.
    pub(crate) fn popup(anchor: Anchor, body: PopupBody, input: Input, rows: Boxed) -> OpenAsk {
        let (columns, height) = rows.cells();
        let ask = PopupAsk::new(popup_kind(&body), anchor, (columns, height), input, body);
        OpenAsk::Popup(ask.painted(rows))
    }

    pub(crate) fn is_tooltip(&self) -> bool {
        matches!(self, OpenAsk::Popup(p) if p.kind() == PopupKind::Tooltip)
    }
}
