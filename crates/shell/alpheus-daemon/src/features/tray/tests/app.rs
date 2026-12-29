//! Tests of `TrayApp`: what it owns at rest.
use crate::features::tray::app::TrayApp;

#[test]
fn a_new_tray_has_no_ask() {
    assert!(!TrayApp::new().frame_asked());
}
