use crate::overlay::scrim::{adds_scrim, scrim_layer};
use smithay_client_toolkit::shell::wlr_layer::Layer;

/// The scrims must share the
/// box's layer (Overlay), not Top — Hyprland draws Top beneath a
/// fullscreen window, which would let a click through to the game
/// instead of closing the launcher.
#[test]
fn scrims_share_the_box_s_overlay_layer_not_top() {
    assert_eq!(scrim_layer(), Layer::Overlay);
}

/// A hot-plugged output only gets
/// a scrim while the launcher is actually open, and only with
/// `wp_viewporter` available.
#[test]
fn adds_scrim_needs_both_an_open_launcher_and_wp_viewporter() {
    assert!(adds_scrim(true, true));
    assert!(!adds_scrim(false, true), "closed: nothing to catch a click outside of");
    assert!(!adds_scrim(true, false), "no wp_viewporter: make_scrim already returns None either way");
    assert!(!adds_scrim(false, false));
}
