//! Captures: the daemon takes screenshots natively. The pure half (the flow, the frame, the paths,
//! the delivery, the selector's and the picker's models, the recorder, the external tools) is the
//! crate `alpheus-captures`; this folder is the glue: the capture's object on `App`, the
//! screencopy protocol, and the two overlays.
//!
//! Never: hold anything at rest; notify a cancel, or a success that did not happen; log a path, a
//! geometry or an output name.
//! See: docs/features/captures.md, docs/decisions.md

pub mod app;
mod capture_mail;
mod lost;
pub mod pick_app;
pub mod screencopy;
pub mod select_app;

pub(crate) use capture_mail::CaptureMail;
pub(crate) use lost::Lost;
pub(crate) use pick_app::{pick_close::PickClose, pick_surface::PickOut};
pub(crate) use select_app::{SelectClose, crosshair, select_surface::SelectOut};

#[cfg(test)]
mod tests;
