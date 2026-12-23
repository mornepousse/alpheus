//! The quick settings panel: its model (`alpheus-quick`, `model/`), the panel's object on `App` and
//! what runs its commands.

pub mod app;
pub(crate) use app::{Out, toggle_state};
pub mod bt_app;
use alpheus_quick::model;
mod spawn;
#[cfg(test)]
pub(crate) use model::switch;
use model::wifi;
pub use model::{
    BAR, BAR_START, Backlight, COALESCE, CONFIRM_AFTER, Focus, Line, Live, Quick, QuickAction, Row, Toggle, WIDTH, describe, focus_of,
    lines, rows, shown,
};
pub(crate) use model::{DndRead, ShieldAsk, battery_body, live, live_with, taken};
#[cfg(test)]
pub(crate) use model::{argv, run};
pub use model::{bt, dnd, shield, vpn};
pub(crate) use spawn::spawn_logged;
