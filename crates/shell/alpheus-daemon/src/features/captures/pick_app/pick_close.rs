//! `PickClose`, why the colour picker closed: a fixed word for the log, an answer for the capture.

use alpheus_captures::steps::pick_answer::PickAnswer;
use alpheus_common::theme::rgb::Rgb;

/// Why the picker closed, for the log: fixed words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickClose {
    /// The colour picked, as the frame holds it.
    Picked(Rgb),
    Cancelled,
    FocusLost,
    OutputGone,
    Replaced,
    Error,
}

impl PickClose {
    pub(super) fn text(self) -> &'static str {
        match self {
            PickClose::Picked(_) => "picked",
            PickClose::Cancelled => "cancelled",
            PickClose::FocusLost => "focus lost",
            PickClose::OutputGone => "output gone",
            PickClose::Replaced => "replaced",
            PickClose::Error => "error",
        }
    }

    /// What this close tells the capture: only the user's gestures are a silent cancel.
    pub(crate) fn answer(self) -> PickAnswer {
        match self {
            PickClose::Picked(colour) => PickAnswer::Colour(colour),
            PickClose::Cancelled | PickClose::FocusLost | PickClose::Replaced => PickAnswer::Cancelled,
            PickClose::OutputGone | PickClose::Error => PickAnswer::Failed,
        }
    }
}
