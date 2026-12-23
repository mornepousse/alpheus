//! Shield mode: the model, the worker and the USB listing (`alpheus-shield`, `shield/`), and the glue that runs its
//! commands and answers its verbs.

pub mod app;
pub(crate) use app::{Out, ShieldApp, Step};
