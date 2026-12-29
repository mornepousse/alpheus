//! The open colour picker, or none: what `App` holds, and what the loop's handlers ask of it.
//!
//! The two questions (is one open, is this surface its) are answered without `App` knowing what
//! is inside.
//!
//! Never: draw or hold a frame when none is open.
//! See: docs/features/captures.md

use super::{OpenPick, PickClose, pick_key, pick_pointer_input};
use crate::features::captures::Lost;
use alpheus_captures::pick::pick_input::PickInput;
use alpheus_captures::pick::pick_state::PickState;
use alpheus_captures::steps::pick_answer::PickAnswer;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::fonts::Fonts;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::seat::keyboard::Keysym;
use smithay_client_toolkit::seat::pointer::PointerEventKind;
use smithay_client_toolkit::shell::WaylandSurface;

/// What the picker answers to an input, a draw or a close: nothing for the root to do, or its end.
#[must_use]
pub(crate) enum PickOut {
    Nothing,
    /// The picker is gone (its surface and frame dropped): the root tells the host, gives the
    /// memory back and hands the answer to the capture `capture`.
    Closed {
        answer: PickAnswer,
        capture: u64,
    },
    /// The picker is gone for the capture's own reset: the root tells the host and gives the memory
    /// back, and the flow is not told (it is resetting).
    Dropped,
}

/// The open picker, if any.
#[derive(Default)]
pub(crate) struct PickSurface {
    open: Option<OpenPick>,
}

/// The close the model's state asks for, the colour read by `colour_at` when one is picked; None
/// while the picking goes on (a redraw).
pub(super) fn verdict(state: PickState, colour_at: impl FnOnce((f64, f64)) -> alpheus_common::theme::rgb::Rgb) -> Option<PickClose> {
    match state {
        PickState::Picking => None,
        PickState::Picked(at) => Some(PickClose::Picked(colour_at(at))),
        PickState::Cancelled => Some(PickClose::Cancelled),
    }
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

    /// The reason the open picker closes with when `lost` happened on `output`; None when it is not
    /// the one it covers (or none is open).
    pub(crate) fn closes_on(&self, lost: Lost, output: &wl_output::WlOutput) -> Option<PickClose> {
        self.covers(output).then(|| lost.pick())
    }

    /// The close for a loss on `output`, made: nothing unless it is the one the picker covers.
    pub(crate) fn lose(&mut self, lost: Lost, output: &wl_output::WlOutput) -> PickOut {
        match self.closes_on(lost, output) {
            Some(why) => self.close(why),
            None => PickOut::Nothing,
        }
    }

    /// A key press or repeat while the picker is open.
    pub(crate) fn key(&mut self, sym: Keysym, fonts: &mut Fonts, roles: &Roles, height: u32) -> PickOut {
        match pick_key(sym) {
            Some(input) => self.input(input, fonts, roles, height),
            None => PickOut::Nothing,
        }
    }

    /// A pointer event on the picker's surface (the caller checked `owns`).
    pub(crate) fn pointer(
        &mut self,
        kind: &PointerEventKind,
        position: (f64, f64),
        fonts: &mut Fonts,
        roles: &Roles,
        height: u32,
    ) -> PickOut {
        match pick_pointer_input(kind, position) {
            Some(input) => self.input(input, fonts, roles, height),
            None => PickOut::Nothing,
        }
    }

    /// Feeds the model, closes on its answer, else redraws.
    fn input(&mut self, input: PickInput, fonts: &mut Fonts, roles: &Roles, height: u32) -> PickOut {
        let Some(open) = self.open.as_mut() else { return PickOut::Nothing };
        match verdict(open.picker.apply(input), |at| open.shot.colour_at(at)) {
            None => self.draw(fonts, roles, height),
            Some(reason) => self.close(reason),
        }
    }

    /// A configure for the picker's surface (the caller checked `owns`).
    pub(crate) fn configured(&mut self, size: (u32, u32), fonts: &mut Fonts, roles: &Roles, height: u32) -> PickOut {
        let Some(open) = self.open.as_mut() else { return PickOut::Nothing };
        open.size = (if size.0 == 0 { open.size.0 } else { size.0 }, if size.1 == 0 { open.size.1 } else { size.1 });
        open.configured = true;
        open.last = None;
        self.draw(fonts, roles, height)
    }

    /// Scale change of the surface (the caller checked `owns`).
    pub(crate) fn scale(&mut self, factor: i32, fonts: &mut Fonts, roles: &Roles, height: u32) -> PickOut {
        let Some(open) = self.open.as_mut() else { return PickOut::Nothing };
        if open.scale == factor {
            return PickOut::Nothing;
        }
        open.scale = factor;
        open.last = None;
        self.draw(fonts, roles, height)
    }

    /// Once per pass of the loop: a draw that waited for a buffer is done once one is free.
    pub(crate) fn after_dispatch(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) -> PickOut {
        if self.open.as_ref().is_some_and(OpenPick::redraw_due) {
            return self.draw(fonts, roles, height);
        }
        PickOut::Nothing
    }

    /// The surface redrawn even if nothing changed (a new theme).
    pub(crate) fn repaint(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) -> PickOut {
        if let Some(open) = self.open.as_mut() {
            open.last = None;
        }
        self.draw(fonts, roles, height)
    }

    /// Draws the picker; one that cannot get a buffer is closed as a failure, so its capture ends
    /// rather than wait for a draw that never comes.
    fn draw(&mut self, fonts: &mut Fonts, roles: &Roles, height: u32) -> PickOut {
        let Some(open) = self.open.as_mut() else { return PickOut::Nothing };
        if open.drawn(fonts, roles, height) {
            return PickOut::Nothing;
        }
        self.close(PickClose::Error)
    }

    /// Drops the surface and the frame, then says what came of it (`PickClose::answer`): a colour,
    /// a cancel or a failure. Nothing when none is open.
    pub(crate) fn close(&mut self, reason: PickClose) -> PickOut {
        self.open.take().map_or(PickOut::Nothing, |open| open.closed(reason))
    }

    /// Drops an open picker and its frame without an answer: for the capture's own reset, which
    /// must not re-enter the flow it is resetting.
    pub(crate) fn discard(&mut self) -> PickOut {
        self.open.take().map_or(PickOut::Nothing, OpenPick::discarded)
    }

    pub(super) fn set(&mut self, open: OpenPick) {
        self.open = Some(open);
    }
}
