//! `Icon`, what a tray item is drawn with.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Icon {
    /// A table glyph, or an override (1 or 2 cells).
    Glyph(String),
    /// Unknown application: drawn bold in the accent colour, no background.
    Letter(char),
}
