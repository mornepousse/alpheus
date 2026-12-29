//! The Bluetooth tab's whole screen at 80 by 24, as a snapshot.

use crate::app::center::testing::ready_app;
use crate::state::tab::Tab;
use crate::ui::testing::draw;
use std::time::Instant;

#[test]
fn the_bluetooth_tab_at_80_by_24_matches_its_snapshot() {
    let mut a = ready_app();
    a.go_tab(Tab::Bluetooth, Instant::now());
    insta::assert_snapshot!("bluetooth_tab", draw(&a, 80, 24).0.join("\n"));
}
