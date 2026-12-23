//! Captures: the daemon takes screenshots natively. The pure half (the flow, the frame, the paths,
//! the delivery, the selector's and the picker's models, the recorder, the external tools) is the
//! crate `alpheus-captures` (`model/`); this folder is the glue: the capture's object on `App`, the
//! screencopy protocol, and the two overlays.
//!
//! Never: hold anything at rest; notify a cancel, or a success that did not happen; log a path, a
//! geometry or an output name.
//! See: docs/features/captures.md, docs/decisions.md

pub mod app;
mod lost;
use alpheus_captures::model;
pub mod pick_app;
pub mod screencopy;
pub mod select_app;

pub(crate) use lost::Lost;
pub use model::Rect;
pub(crate) use model::{
    Finish, Flow, GRAB_LIMIT, Goal, Job, Notice, PickAnswer, Plan, Refusal, Scope, SelectorAnswer, Step, ToolEnd, notice, plan, tools_named,
};
pub(crate) use pick_app::{PickClose, PickOut};
pub(crate) use select_app::{SelectClose, SelectOut, crosshair};

#[cfg(test)]
mod tests;
