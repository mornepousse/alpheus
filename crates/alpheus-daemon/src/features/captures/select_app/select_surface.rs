//! The open area selector, or none: what `App` holds, and the questions the loop's handlers ask of
//! it (whose surface, which output, drawn again) without `App` knowing what is inside.
//!
//! Never: draw or hold a frame when none is open.
//! See: docs/features/captures.md

use super::SelectClose;
use super::open_select::OpenSelect;
use crate::features::captures::{At, Lost};
use crate::painter::Fonts;
use alpheus_common::theme::Roles;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};

/// The open selector, if any.
#[derive(Default)]
pub(crate) struct SelectSurface {
    open: Option<OpenSelect>,
}

impl SelectSurface {
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Whether `surface` is the open selector's: checked outside any guard.
    pub(crate) fn owns(&self, surface: &wl_surface::WlSurface) -> bool {
        self.open.as_ref().is_some_and(|o| o.owns(surface))
    }

    /// Whether the open selector covers `output`.
    fn covers(&self, output: &wl_output::WlOutput) -> bool {
        self.open.as_ref().is_some_and(|o| o.covers(output))
    }

    /// The reason the open selector closes with when `lost` happened `at` its surface or output;
    /// None when it is not its own (or none is open).
    pub(crate) fn closes_on(&self, lost: Lost, at: At<'_>) -> Option<SelectClose> {
        let ours = match at {
            At::Surface(surface) => self.owns(surface),
            At::Output(output) => self.covers(output),
        };
        ours.then(|| lost.select())
    }

    pub(super) fn get_mut(&mut self) -> Option<&mut OpenSelect> {
        self.open.as_mut()
    }

    pub(super) fn set(&mut self, open: OpenSelect) {
        self.open = Some(open);
    }

    pub(super) fn take(&mut self) -> Option<OpenSelect> {
        self.open.take()
    }

    /// A configure for the surface (the caller checked `owns`).
    pub(crate) fn configured(&mut self, size: (u32, u32), fonts: &mut Fonts, roles: &Roles, height: u32) {
        if let Some(open) = self.open.as_mut() {
            open.configure(size, fonts, roles, height);
        }
    }

    /// A scale change of the surface (the caller checked `owns`).
    pub(crate) fn scale(&mut self, factor: i32, fonts: &mut Fonts, roles: &Roles, height: u32) {
        if let Some(open) = self.open.as_mut() {
            open.rescale(factor, fonts, roles, height);
        }
    }

    /// Once per pass of the loop: a draw that waited for a buffer is done once one is free.
    pub(crate) fn after_dispatch(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        if let Some(open) = self.open.as_mut() {
            open.after_dispatch(fonts, roles, height);
        }
    }

    /// The surface drawn again even if nothing changed (a new theme).
    pub(crate) fn repaint(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) {
        if let Some(open) = self.open.as_mut() {
            open.repaint(fonts, roles, height);
        }
    }
}
