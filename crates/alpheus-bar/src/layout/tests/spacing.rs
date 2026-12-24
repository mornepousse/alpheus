//! Which styles space their modules with separators.

use super::super::spacing::*;
use alpheus_common::theme::settings::style::BarStyle;

#[test]
fn only_flat_uses_separators() {
    for style in BarStyle::ALL {
        let want = if style == BarStyle::Flat { Spacing::Separators } else { Spacing::Blocks };
        assert_eq!(spacing(style), want, "{style:?}");
    }
}
