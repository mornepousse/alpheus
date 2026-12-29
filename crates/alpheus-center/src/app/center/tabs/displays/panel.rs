//! The settings panel's draft and the "Save current" dialog: plain data, no logic.
//!
//! See: docs/features/displays.md.

use crate::app::center::tabs::displays::settings_panel::panel_field::PanelField;
use crate::app::center::tabs::displays::settings_panel::place_choice::PlaceChoice;
use alpheus_ipc::displays::geometry::align::Align;
use alpheus_ipc::displays::mode::Mode;
use alpheus_ipc::displays::scale::Scale;

/// Settings panel for an output: draft sent by "Apply".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    /// Connector of the output being adjusted.
    pub output: String,
    pub field: PanelField,
    pub mode: Mode,
    pub scale: Scale,
    pub transform: u8,
    pub place: PlaceChoice,
    /// Description of the reference screen.
    pub reference: Option<String>,
    pub align: Align,
    /// Current position (offset from the inferred origin).
    pub free: Option<(i32, i32)>,
    /// Mode search in progress ("/").
    pub query: Option<String>,
}
