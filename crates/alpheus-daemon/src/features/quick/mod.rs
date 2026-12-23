//! The quick settings panel: its model (`alpheus-quick`), the panel's object on `App` and
//! what runs its commands.

pub mod app;
pub(crate) use app::{Out, toggle_state};
pub mod bt_app;
use alpheus_quick::details;
mod spawn;
use alpheus_quick::layout::draw::rows;
use alpheus_quick::panel::dnd_read::DndRead;
use alpheus_quick::panel::quick::describe;
#[cfg(test)]
use alpheus_quick::panel::quick::{argv, run};
use alpheus_quick::panel::types::{live, live_with};
#[cfg(test)]
use details::bt;
use details::wifi;
pub(crate) use spawn::spawn_logged;
