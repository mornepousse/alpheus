//! Do-not-disturb: the mode's model (`model`) and the glue that keeps its file, its end and the bell.

use alpheus_notify::dnd as model;
pub use model::Dnd;

mod app;
pub(crate) use app::DndApp;
pub(crate) use app::Out;
pub(crate) use app::dnd_end_unix;
pub(crate) use app::muted_bell;
pub(crate) use app::sharing_enabled;
