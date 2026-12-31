//! `View`, what one surface shows.

use crate::password::show::Show;

/// One surface's content: the time and date (every output), the field, Caps Lock and active
/// keyboard layout on multi-layout keymaps (the active output only).
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub time: &'a str,
    pub date: &'a str,
    /// Some on the active output only.
    pub field: Option<Show>,
    pub caps: bool,
    /// Short active keyboard layout (`us`, `fr`, …) when multiple layouts exist, active output only.
    pub layout: Option<&'a str>,
    /// The system's message under "Account refused by the system" (the active output only).
    pub detail: Option<&'a str>,
}
