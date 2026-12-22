//! What the compositor took from an open capture overlay (selector or picker), and the reason each
//! loss closes it with: the shared handlers (layers, keyboard, outputs) say what happened,
//! and the lookup of the surface (`wayland/surface_id.rs`) says whose it is.
//!
//! Never: close anything here; read a clock, a file or the environment; log.
//! See: docs/features/captures.md

use super::{PickClose, SelectClose};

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
