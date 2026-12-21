//! What the compositor took from an open capture overlay (selector or picker), and the reason each
//! loss closes it with: the shared handlers (layers, keyboard, outputs) say what happened and where,
//! the overlays decide whether it is theirs and why they close.
//!
//! Never: close anything here; read a clock, a file or the environment; log.
//! See: docs/features/captures.md

use super::{PickClose, SelectClose};
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};

/// What happened to the overlay's surface or output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lost {
    /// The compositor closed a layer surface.
    LayerClosed,
    /// The keyboard left a surface.
    FocusLeft,
    /// An output was destroyed.
    OutputGone,
}

/// Where it happened: the surface or the output the event names.
#[derive(Clone, Copy)]
pub(crate) enum At<'a> {
    Surface(&'a wl_surface::WlSurface),
    Output(&'a wl_output::WlOutput),
}

impl Lost {
    /// The selector's reason for this loss.
    pub(crate) fn select(self) -> SelectClose {
        match self {
            Lost::LayerClosed | Lost::OutputGone => SelectClose::OutputGone,
            Lost::FocusLeft => SelectClose::FocusLost,
        }
    }

    /// The picker's reason for this loss.
    pub(crate) fn pick(self) -> PickClose {
        match self {
            Lost::LayerClosed | Lost::OutputGone => PickClose::OutputGone,
            Lost::FocusLeft => PickClose::FocusLost,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_layer_or_a_gone_output_is_the_compositors_doing_and_a_left_focus_is_the_users() {
        for lost in [Lost::LayerClosed, Lost::OutputGone] {
            assert_eq!(lost.select(), SelectClose::OutputGone);
            assert_eq!(lost.pick(), PickClose::OutputGone);
        }
        assert_eq!(Lost::FocusLeft.select(), SelectClose::FocusLost);
        assert_eq!(Lost::FocusLeft.pick(), PickClose::FocusLost);
    }
}
