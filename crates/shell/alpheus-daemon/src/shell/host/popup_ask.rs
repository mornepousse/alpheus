//! An ask to open a popup.

use super::*;

/// An ask to open a popup: the owner built the body and its size, as it always did.
pub(crate) struct PopupAsk {
    kind: PopupKind,
    anchor: Anchor,
    /// Columns and rows of cells.
    cells: (u16, u16),
    input: Input,
    /// Taken by the applier once the popup exists (`Host::take_body`); until then the ask can still
    /// be refused with it.
    body: Option<PopupBody>,
    /// The rows to paint once it is open (the owner's first paint).
    paint: Option<Box<Boxed>>,
}

impl PopupAsk {
    pub(crate) fn new(kind: PopupKind, anchor: Anchor, cells: (u16, u16), input: Input, body: PopupBody) -> Self {
        PopupAsk { kind, anchor, cells, input, body: Some(body), paint: None }
    }

    /// The rows painted once the popup is open.
    pub(crate) fn painted(mut self, rows: Boxed) -> Self {
        self.paint = Some(Box::new(rows));
        self
    }

    pub(crate) fn kind(&self) -> PopupKind {
        self.kind
    }

    pub(crate) fn anchor(&self) -> &Anchor {
        &self.anchor
    }

    pub(crate) fn cells(&self) -> (u16, u16) {
        self.cells
    }

    pub(crate) fn input(&self) -> Input {
        self.input
    }

    /// Taken by the applier once the popup exists; until then the ask can still be refused with it.
    pub(super) fn take_body(&mut self) -> Option<PopupBody> {
        self.body.take()
    }

    /// What is left of the body, for a refusal.
    pub(super) fn into_body(self) -> Option<PopupBody> {
        self.body
    }
}

impl PopupAsk {
    /// The first paint, for the host once the popup is open.
    pub(super) fn into_paint(self) -> Option<Boxed> {
        self.paint.map(|rows| *rows)
    }
}
