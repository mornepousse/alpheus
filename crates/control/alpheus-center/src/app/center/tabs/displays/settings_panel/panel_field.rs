//! `PanelField`, a field of an output's panel.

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
