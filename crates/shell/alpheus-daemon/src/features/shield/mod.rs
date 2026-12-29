//! Shield mode's glue: it runs its commands and answers its verbs.
//!
//! The model, the worker and the USB listing are in `alpheus-shield` (`shield/`).

pub mod app;
pub(crate) use app::{ShieldApp, out::Out, step::Step};
