//! Tests of the list row.

use super::super::row::*;
use crate::layout::grid::Grid;
use crate::layout::grid::style::Style;

/// The launcher's result row, rebuilt through `list::row`: the same text and styles as its
/// snapshots (icon ACCENT, name NORMAL, kind MUTED one cell from the end; selected: SELECTED
/// from `start` to the pane's end).
#[test]
fn row_draws_like_the_launcher_result() {
    let mut g = Grid::empty(30);
    let r =
        Row { icon: Some('#'), icon_style: Style::ACCENT, text: "Firefox", right: "Web Browser", style: Style::NORMAL, selected: false };
    row(&mut g, 1, 29, &r);
    assert_eq!(g.text(), "  # Firefox      Web Browser  ");
    assert_eq!(g.styles(), format!("..a{}{}..", ".".repeat(14), "m".repeat(11)));
    let mut g = Grid::empty(30);
    row(&mut g, 1, 29, &Row { selected: true, ..r });
    assert_eq!(g.text(), "  # Firefox      Web Browser  ");
    assert_eq!(g.styles(), ".SSSSSSSSSSSSSSSSSSSSSSSSSSSS.");
    let mut g = Grid::empty(30);
    row(
        &mut g,
        1,
        29,
        &Row { icon: None, icon_style: Style::MUTED, text: &"x".repeat(40), right: "", style: Style::MUTED, selected: false },
    );
    assert_eq!(g.text(), format!("  {}…  ", "x".repeat(25)), "no right text: the text runs to one cell from the end");
    assert_eq!(g.styles(), format!("..{}..", "m".repeat(26)));
}

/// The menu's toggles (checks and radios in accent2) and the launcher's icons each keep
/// their own style; on the selected row, everything is the selection.
#[test]
fn the_icon_has_its_own_style_until_selected() {
    let mut g = Grid::empty(12);
    let r = Row { icon: Some('✓'), icon_style: Style::ACCENT2, text: "Mute", right: "", style: Style::NORMAL, selected: false };
    row(&mut g, 1, 11, &r);
    assert_eq!(&g.styles()[..4], "..b.", "{}", g.styles());
    let mut g = Grid::empty(12);
    row(&mut g, 1, 11, &Row { selected: true, ..r });
    assert_eq!(g.styles(), ".SSSSSSSSSS.");
}
