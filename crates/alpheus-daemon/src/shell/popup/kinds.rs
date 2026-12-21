//! What the generic popup code calls for one module popup: a `match` on the kind. The calendar and
//! the quick panel are arms; the six others are still rows of `POPUPS` (`ModulePopup::row`) until
//! they move.

use super::*;
use crate::features::quick::Focus;

impl ModulePopup {
    /// This popup's row of `POPUPS`; None for the kinds that are arms below.
    pub(crate) fn row(self) -> Option<&'static PopupOps> {
        POPUPS.iter().find(|row| row.kind == self)
    }
}

impl App {
    /// A press on its module (`click`, wayland/mod.rs): opens `p` under `anchor`, or closes it when
    /// it is open. `target` is the zone pressed (the quick panel's section).
    pub(crate) fn module_toggle(&mut self, p: ModulePopup, qh: &QueueHandle<App>, anchor: Anchor, target: &Target) {
        match p {
            ModulePopup::Calendar => self.calendar_toggle(qh, anchor),
            ModulePopup::Quick => self.quick_toggle(qh, Some(anchor), Focus::of(target)),
            other => {
                if let Some(row) = other.row() {
                    (row.toggle)(self, qh, anchor, target);
                }
            }
        }
    }

    /// A key while `p` is open.
    pub(super) fn module_key(&mut self, p: ModulePopup, k: Key) {
        match p {
            ModulePopup::Calendar => self.calendar_key(k),
            ModulePopup::Quick => self.quick_key(k),
            other => {
                if let Some(row) = other.row() {
                    (row.key)(self, k);
                }
            }
        }
    }

    /// The pointer on `p`, at a cell (column, row) of its rows; None: in the frame's margin.
    pub(super) fn module_pointer(&mut self, p: ModulePopup, cell: Option<(u16, u16)>, kind: PopupPointer) {
        match p {
            ModulePopup::Calendar => self.calendar_pointer(cell, kind),
            ModulePopup::Quick => self.quick_pointer(cell, kind),
            other => {
                if let Some(row) = other.row() {
                    (row.pointer)(self, cell, kind);
                }
            }
        }
    }

    /// `popup_close`, before the body of `p` goes: what still needs it (the quick panel's sliders).
    pub(super) fn module_flush(&mut self, p: ModulePopup) {
        match p {
            ModulePopup::Calendar => {}
            ModulePopup::Quick => self.quick_flush(),
            other => {
                if let Some(row) = other.row() {
                    (row.flush)(self);
                }
            }
        }
    }

    /// `popup_close`, once the body of `p` is dropped, whatever the reason: its timers and taps go.
    pub(super) fn module_closed(&mut self, p: ModulePopup) {
        match p {
            ModulePopup::Calendar => {}
            ModulePopup::Quick => self.quick_closed(),
            other => {
                if let Some(row) = other.row() {
                    (row.closed)(self);
                }
            }
        }
    }
}
