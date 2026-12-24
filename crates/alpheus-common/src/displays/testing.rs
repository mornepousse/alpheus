//! Test helpers, shared with the TUI's tests (`testing` feature, enabled
//! only in its dev-dependencies).

use super::active::Active;
use super::mode::Mode;
use super::output::Output;
use super::scale::Scale;

pub const INTERNAL: &str = "Interne Dalle 0x0001";
pub const ALPHA: &str = "Alpha Modèle 1 SERIE0001";
pub const BRAVO: &str = "Bravo Modèle 2 SERIE0002";

pub fn mode(w: u32, h: u32, r: u32) -> Mode {
    Mode { width: w, height: h, refresh: r }
}

/// Enabled output, scale 1, no rotation; its mode is also the only one in its list.
pub fn on(name: &str, desc: &str, w: u32, h: u32, x: i32, y: i32) -> Output {
    let m = mode(w, h, 60);
    Output {
        name: name.into(),
        description: desc.into(),
        compositor_description: String::new(),
        modes: vec![m],
        displaylink: false,
        active: Some(Active { mode: m, x, y, scale: Scale::ONE, transform: 0 }),
    }
}

pub fn off(name: &str, desc: &str) -> Output {
    Output {
        name: name.into(),
        description: desc.into(),
        compositor_description: String::new(),
        modes: vec![mode(1920, 1080, 60)],
        displaylink: false,
        active: None,
    }
}

/// Real layout of the machine (anonymised readout): Alpha (DisplayLink)
/// at the top at 213, Bravo (240 Hz) to its right, the internal panel
/// below, at x = 0.
pub fn machine() -> Vec<Output> {
    let mut alpha = on("DVI-I-1", ALPHA, 1920, 1080, 213, 0);
    alpha.displaylink = true;
    let mut bravo = on("HDMI-A-1", BRAVO, 1920, 1080, 2133, 0);
    bravo.modes = vec![mode(1920, 1080, 60), mode(1920, 1080, 240)];
    if let Some(a) = &mut bravo.active {
        a.mode = mode(1920, 1080, 240);
    }
    vec![on("eDP-1", INTERNAL, 2560, 1600, 0, 1080), alpha, bravo]
}
