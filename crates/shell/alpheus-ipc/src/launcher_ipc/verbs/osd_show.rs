//! `OsdShow`, the payload of `--osd show`: either a level gauge (`0..=100`) or a text/state pill.

/// Scriptable pill asked by `alpheus-launch --osd show`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OsdShow {
    /// Gauge pill: optional single-char icon and percentage (`0..=100`).
    Level { icon: Option<char>, percent: u8 },
    /// Text/state pill: optional single-char icon, primary label, and optional right-aligned word.
    Text { icon: Option<char>, label: String, word: String },
}
