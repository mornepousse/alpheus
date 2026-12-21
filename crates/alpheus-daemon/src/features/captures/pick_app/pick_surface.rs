//! The open colour picker, or none: what `App` holds, and the two questions the loop's handlers ask
//! of it (is one open, is this surface its) without `App` knowing what is inside.
//!
//! Never: draw or hold a frame when none is open.
//! See: docs/features/captures.md

use super::{OpenPick, PickClose};
use crate::features::captures::{At, Lost};
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::shell::WaylandSurface;

/// The open picker, if any.
#[derive(Default)]
pub(crate) struct PickSurface {
    open: Option<OpenPick>,
}

impl PickSurface {
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Whether `surface` is the open picker's: checked outside any guard.
    pub(crate) fn owns(&self, surface: &wl_surface::WlSurface) -> bool {
        self.open.as_ref().is_some_and(|o| o.layer.wl_surface() == surface)
    }

    /// Whether the open picker covers `output`: the one its frame was taken of.
    fn covers(&self, output: &wl_output::WlOutput) -> bool {
        self.open.as_ref().is_some_and(|o| o.output.as_ref() == Some(output))
    }

    /// The reason the open picker closes with when `lost` happened `at` its surface or output;
    /// None when it is not its own (or none is open).
    pub(crate) fn closes_on(&self, lost: Lost, at: At<'_>) -> Option<PickClose> {
        let ours = match at {
            At::Surface(surface) => self.owns(surface),
            At::Output(output) => self.covers(output),
        };
        ours.then(|| lost.pick())
    }

    pub(super) fn get(&self) -> Option<&OpenPick> {
        self.open.as_ref()
    }

    pub(super) fn get_mut(&mut self) -> Option<&mut OpenPick> {
        self.open.as_mut()
    }

    pub(super) fn set(&mut self, open: OpenPick) {
        self.open = Some(open);
    }

    pub(super) fn take(&mut self) -> Option<OpenPick> {
        self.open.take()
    }
}
