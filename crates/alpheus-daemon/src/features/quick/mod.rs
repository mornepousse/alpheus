//! The quick settings panel: its model (`alpheus-quick`, `model/`), the panel's object on `App` and
//! what runs its commands.

pub mod app;
pub(crate) use app::{Out, toggle_state};
pub mod bt_app;
use alpheus_quick::model;
mod spawn;
#[cfg(test)]
use model::bt;
use model::wifi;
use model::{DndRead, live, live_with};
#[cfg(test)]
use model::{argv, run};
use model::{describe, rows};
pub(crate) use spawn::spawn_logged;
