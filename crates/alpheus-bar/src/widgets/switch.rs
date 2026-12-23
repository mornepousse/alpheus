//! The switch a row shows on its right: the quick panel's toggles and the launcher's switch rows.
//!
//! Never: draw anything but these three fixed texts.

use crate::layout::grid::Style;

/// A toggle's state, 7 cells: ` ON  ● ` filled in the accent, ` ○ off ` on a pill, `·` dim when
/// unknown.
pub fn switch(on: Option<bool>) -> (&'static str, Style) {
    match on {
        Some(true) => (" ON  ● ", Style::ACTIVE),
        Some(false) => (" ○ off ", Style::SURFACE),
        None => ("·", Style::MUTED),
    }
}

#[cfg(test)]
mod tests {
    use super::switch;
    use crate::layout::grid::text_width;

    #[test]
    fn a_known_state_is_seven_cells_and_an_unknown_one_a_dot() {
        assert_eq!(text_width(switch(Some(true)).0), 7);
        assert_eq!(text_width(switch(Some(false)).0), 7);
        assert_eq!(switch(None).0, "·");
    }
}
