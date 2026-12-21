//! What is shown right now, as the host reads it.

use super::*;

/// What is shown right now, read from the owners at each step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Facts {
    /// The open popup and whether it grabs.
    popup: Option<(PopupKind, bool)>,
    launcher: bool,
    notes: bool,
    select: bool,
    pick: bool,
}

impl Facts {
    pub(crate) fn new(popup: Option<(PopupKind, bool)>, launcher: bool, notes: bool, select: bool, pick: bool) -> Self {
        Facts { popup, launcher, notes, select, pick }
    }

    pub(crate) fn popup(&self) -> Option<(PopupKind, bool)> {
        self.popup
    }

    pub(crate) fn shows(&self, what: Shown) -> bool {
        match what {
            Shown::Popup => self.popup.is_some(),
            Shown::Overlay(o) => self.overlay(o),
        }
    }

    pub(crate) fn overlay(&self, o: OverlayKind) -> bool {
        match o {
            OverlayKind::Launcher => self.launcher,
            OverlayKind::Notes => self.notes,
            OverlayKind::Select => self.select,
            OverlayKind::Pick => self.pick,
        }
    }

    /// The overlays shown, in a fixed order.
    pub(crate) fn overlays(&self) -> impl Iterator<Item = OverlayKind> + '_ {
        [OverlayKind::Launcher, OverlayKind::Notes, OverlayKind::Select, OverlayKind::Pick].into_iter().filter(|&o| self.overlay(o))
    }

    /// Whether something wants the keyboard: an overlay or a grabbing popup.
    pub(crate) fn wants_keyboard(&self) -> bool {
        self.overlays().next().is_some() || self.popup.is_some_and(|(_, grabs)| grabs)
    }

    #[cfg(test)]
    pub(super) fn set_popup(&mut self, popup: Option<(PopupKind, bool)>) {
        self.popup = popup;
    }

    #[cfg(test)]
    pub(super) fn set_overlay(&mut self, o: OverlayKind, shown: bool) {
        match o {
            OverlayKind::Launcher => self.launcher = shown,
            OverlayKind::Notes => self.notes = shown,
            OverlayKind::Select => self.select = shown,
            OverlayKind::Pick => self.pick = shown,
        }
    }
}
