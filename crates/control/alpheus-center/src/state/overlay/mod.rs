//! `Overlay`, what is open over the tab.

pub mod asked;
pub mod confirm;
pub mod palette;

use crate::app::center::tabs::displays::keep::Keep;
use crate::app::center::tabs::displays::{Panel, SaveDialog};
use crate::app::center::tabs::settings;
use crate::backends::diagnostics::unit_action::UnitAction;
use crate::diagnostics::query::scope::Scope;
use crate::state::overlay::confirm::Confirm;
use crate::state::overlay::palette::Palette;

/// What is drawn over the tab and takes the keys first; at most one at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Overlay {
    None,
    Help,
    Palette(Palette),
    Confirm(Confirm),
    /// "Keep these settings?" (display-trial countdown).
    Keep(Keep),
    /// Settings panel for an output.
    Panel(Panel),
    /// "Save current": display profile name.
    SaveProfile(SaveDialog),
    /// The Settings tab's text box (a text, a path, an entry of a list).
    SettingText(settings::TextEdit),
    /// Show as TOML: the page's saved lines, read-only.
    SettingToml(settings::TomlView),
    /// `Add a rule…`: the apps of the notification history, then `Other…`.
    AppPicker(settings::AppPicker),
    /// Do not disturb's six durations (Home); the choice under the cursor, an index of
    /// `dnd_choices::CHOICES`.
    DndDurations(usize),
    /// "Restart this unit?": a failed or looping unit's action. Focus starts on "Cancel".
    UnitConfirm {
        scope: Scope,
        unit: String,
        action: UnitAction,
        yes_focused: bool,
    },
}
