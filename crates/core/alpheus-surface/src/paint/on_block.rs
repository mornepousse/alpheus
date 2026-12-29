//! The pills' text colours over a block's cells, and the cells whose own colours win.

use crate::grid::style::Style;
use crate::grid::tint::Tint;
use alpheus_common::theme::rgb::Rgb;

/// The pills text colours over the cells [start, end) of one block: `ink` for normal text, `muted`
/// for a muted cell (`Tint::FgDim`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnBlock {
    pub start: u16,
    pub end: u16,
    pub ink: Rgb,
    pub muted: Rgb,
    /// The cells' glyphs are not drawn (a dot stands in for the icon).
    pub hidden: bool,
}

/// A cell whose colours win over a pill's ink: warn, error (attention), urgent, or any cell with
/// its own background (the active workspace on `accent_container`).
pub fn in_state(s: Style) -> bool {
    s.bg != Tint::Bg || matches!(s.fg, Tint::Warn | Tint::Error | Tint::Urgent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::hue::Hue;

    /// Warn, error, urgent and attention (rendered as ERROR) win over the pill's ink, and
    /// so does any cell carrying its own background (the active workspace).
    #[test]
    fn states_are_warn_error_urgent_and_any_cell_with_its_own_background() {
        for s in [Style::WARN, Style::ERROR, Style::URGENT, Style::ACTIVE, Style::SURFACE, Style::SELECTED] {
            assert!(in_state(s), "{s:?}");
        }
        for s in [Style::NORMAL, Style::MUTED, Style::hue(Hue::Green), Style::ACCENT, Style::BOLD_ACCENT] {
            assert!(!in_state(s), "{s:?}");
        }
    }
}
