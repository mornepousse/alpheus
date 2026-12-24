//! The settings panel's draft and the "Save current" dialog: plain data, no logic.
//!
//! See: docs/features/displays.md.

use crate::displays::geometry::align::Align;
use crate::displays::geometry::relation::Relation;
use crate::displays::mode::Mode;
use crate::displays::scale::Scale;

/// A field of the settings panel, from the top: `Mode`, `Scale`, `Rotation`, `Place`, `Cancel` and
/// `Apply` are always shown, `Reference` and `Align` only while the placement is relative to another
/// screen (`panel_fields`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelField {
    Mode,
    Scale,
    Rotation,
    Place,
    Reference,
    Align,
    Cancel,
    Apply,
}

/// Placement chosen in the panel. `Free`: current position, not
/// reproducible through a relation (offered only in that case).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceChoice {
    Free,
    Origin,
    Rel(Relation),
}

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

/// "Save current": name entry, then confirmation if it already exists.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SaveDialog {
    pub name: String,
    pub replace: bool,
    pub yes_focused: bool,
}
