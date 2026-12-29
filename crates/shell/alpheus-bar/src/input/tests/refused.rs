//! A click whose filled command is none (a NUL from the compositor) starts nothing.

use super::super::actions::*;
use super::super::button::Button;
use super::actions::{bar, workspace};

#[test]
fn a_value_holding_a_nul_gives_no_action() {
    assert_eq!(action(&bar(), "DP-1", &workspace("a\0b", "DP-1"), Button::Left), None);
    assert!(action(&bar(), "DP-1", &workspace("4", "DP-1"), Button::Left).is_some());
}
