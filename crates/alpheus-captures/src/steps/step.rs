//! `Step`, what the glue does next.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

use crate::pixels::rect::Rect;
use crate::steps::finish::Finish;
use alpheus_common::theme::rgb::Rgb;

/// What the glue does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Open the selector.
    Select,
    /// Wait for the compositor to have dealt with what just closed (the selector's surface, a menu
    /// the verb came from: a round trip), then `Flow::settled`.
    Settle,
    /// Ask for a frame of the output; the area (logical pixels) is None for the whole screen.
    Grab(Option<Rect>),
    /// Hand the frame to the worker.
    Encode,
    /// Open the colour picker over the frame.
    Pick,
    /// Hand the picked colour to the worker, which copies its value.
    Copy(Rgb),
    /// Start the external tool on the image the worker wrote.
    RunTool,
    /// Hand the annotation tool's image to the worker, which copies it.
    CopyAnnotated,
    /// Hand the recognised text to the worker, which copies it.
    CopyText(String),
    /// Start the recorder on the output, or on this area of it (logical pixels); the flow is at rest
    /// again (a recording runs beside the captures, never in their slot).
    Record(Option<Rect>),
    /// It is over: show `notice(finish)`.
    Finish(Finish),
    /// Not for this flow (out of turn, or no capture asked): do nothing.
    Nothing,
}
