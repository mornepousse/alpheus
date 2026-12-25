//! The open area selector, or none: what `App` holds, and what the loop's handlers ask of it.
//!
//! The questions (whose surface, which output, drawn again) are answered without `App` knowing
//! what is inside.
//!
//! Never: draw or hold a frame when none is open.
//! See: docs/features/captures.md

use super::open_select::OpenSelect;
use super::{SelectClose, pointer_input, released_input, sel_key};
use crate::features::captures::Lost;
use alpheus_captures::select::sel_input::SelInput;
use alpheus_captures::select::sel_state::SelState;
use alpheus_captures::steps::selector_answer::SelectorAnswer;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::fonts::Fonts;
use alpheus_surface::keys::mods::Mods;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::seat::keyboard::Keysym;
use smithay_client_toolkit::seat::pointer::PointerEventKind;

/// What the selector answers to an input or a close: nothing for the root to do, or its end.
#[must_use]
pub(crate) enum SelectOut {
    Nothing,
    /// The selector is gone (its surface and frames dropped): the root tells the host, gives the
    /// memory back and hands the answer to the capture that opened it (`capture`; None: the debug
    /// verb's, which answers nobody).
    Finished {
        output: Option<wl_output::WlOutput>,
        answer: SelectorAnswer,
        capture: Option<u64>,
    },
}

/// The open selector, if any.
#[derive(Default)]
pub(crate) struct SelectSurface {
    open: Option<OpenSelect>,
}

/// The close the model's state asks for; None while the selection goes on (a redraw).
pub(super) fn verdict(state: SelState) -> Option<SelectClose> {
    match state {
        SelState::Selecting => None,
        SelState::Done(rect) => Some(SelectClose::Done(rect)),
        SelState::Cancelled => Some(SelectClose::Cancelled),
    }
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

    /// The reason the open selector closes with when `lost` happened on `output`; None when it is not
    /// the one it covers (or none is open).
    pub(crate) fn closes_on(&self, lost: Lost, output: &wl_output::WlOutput) -> Option<SelectClose> {
        self.covers(output).then(|| lost.select())
    }

    /// The close for a loss on `output`, made: nothing unless it is the one the selector covers.
    pub(crate) fn lose(&mut self, lost: Lost, output: &wl_output::WlOutput) -> SelectOut {
        match self.closes_on(lost, output) {
            Some(why) => self.close(why),
            None => SelectOut::Nothing,
        }
    }

    /// A key press or repeat while the selector is open.
    pub(crate) fn key(&mut self, sym: Keysym, mods: Mods, fonts: &mut Fonts, roles: &Roles, height: u32) -> SelectOut {
        match sel_key(sym) {
            Some(key) => self.input(SelInput::Key(key, mods), fonts, roles, height),
            None => SelectOut::Nothing,
        }
    }

    /// A key release: only Space's matters, the move it held ends.
    pub(crate) fn key_released(&mut self, sym: Keysym, fonts: &mut Fonts, roles: &Roles, height: u32) -> SelectOut {
        match released_input(sym) {
            Some(input) => self.input(input, fonts, roles, height),
            None => SelectOut::Nothing,
        }
    }

    /// A pointer event on the selector's surface (the caller checked `owns`).
    pub(crate) fn pointer(
        &mut self,
        kind: &PointerEventKind,
        position: (f64, f64),
        fonts: &mut Fonts,
        roles: &Roles,
        height: u32,
    ) -> SelectOut {
        match pointer_input(kind, position) {
            Some(input) => self.input(input, fonts, roles, height),
            None => SelectOut::Nothing,
        }
    }

    /// Feeds the model, closes on its answer, else redraws.
    fn input(&mut self, input: SelInput, fonts: &mut Fonts, roles: &Roles, height: u32) -> SelectOut {
        let Some(open) = self.open.as_mut() else { return SelectOut::Nothing };
        match verdict(open.apply(input)) {
            None => {
                open.draw(fonts, roles, height);
                SelectOut::Nothing
            }
            Some(reason) => self.close(reason),
        }
    }

    /// Drops the surface and the frames, then says what came of it (`SelectClose::answer`): an
    /// area, a cancel or a failure. Nothing when none is open.
    pub(crate) fn close(&mut self, reason: SelectClose) -> SelectOut {
        self.open.take().map_or(SelectOut::Nothing, |open| open.closed(reason))
    }

    pub(super) fn set(&mut self, open: OpenSelect) {
        self.open = Some(open);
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
