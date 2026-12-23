//! `Verb`, a built-in action a button can be bound to.

use serde::Deserialize;

/// A built-in action a button can be bound to instead of a command (`[bindings.<module>]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verb {
    /// Nothing: the button's default silenced.
    None,
    /// The module's own popup (it must have one; the quick panel needs `quick` in `modules`).
    Popup,
    /// The quick panel (needs `quick` in `modules`).
    Quick,
    /// `[actions] open_tab` with the module's control-center tab (it must have one).
    OpenTab,
    /// Toggles the launcher, as its button does.
    Launcher,
    /// Toggles do not disturb (needs `notifications` in `modules`).
    Dnd,
    /// Toggles the default sink's mute.
    Mute,
}
