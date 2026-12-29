use super::super::background::*;
use crate::layout::grid::cell::Cell;
use crate::layout::grid::style::Style;

#[test]
fn active_runs_are_the_active_workspace_cells() {
    let c = |style| Cell { ch: ' ', style };
    let cells = [c(Style::NORMAL), c(Style::ACTIVE), c(Style::ACTIVE), c(Style::URGENT), c(Style::ACTIVE)];
    assert_eq!(active_runs(&cells).collect::<Vec<_>>(), [(1, 3), (4, 5)]);
    assert_eq!(active_runs(&[]).count(), 0);
}
