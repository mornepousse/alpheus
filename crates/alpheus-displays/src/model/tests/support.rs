//! The heads and the wishes the model's tests build.

use crate::model::head::Head;
use crate::model::head_mode::HeadMode;
use alpheus_common::displays::active::Active;
use alpheus_common::displays::mode::Mode;
use alpheus_common::displays::scale::Scale;
use alpheus_common::displays::step::Step;

pub(super) fn m(width: i32, height: i32, mhz: i32, preferred: bool) -> HeadMode {
    HeadMode { width, height, mhz, preferred }
}

pub(super) fn head(name: &str, modes: Vec<HeadMode>, current: Option<usize>) -> Head {
    Head {
        name: name.into(),
        description: format!("Acme Panel {name} (via cable)"),
        make: "Acme".into(),
        model: "P24".into(),
        serial: "S1".into(),
        enabled: current.is_some(),
        modes,
        current,
        x: 0,
        y: 0,
        scale: 1.0,
        transform: 0,
        displaylink: false,
    }
}

pub(super) fn want(w: u32, h: u32, r: u32) -> Mode {
    Mode { width: w, height: h, refresh: r }
}

pub(super) fn sixty() -> Head {
    head("DP-1", vec![m(1920, 1080, 59_940, false), m(1920, 1080, 60_000, true)], Some(0))
}

pub(super) fn step(out: &str, mode: Mode, x: i32) -> Step {
    Step { output: out.into(), active: Some(Active { mode, x, y: 0, scale: Scale(1000), transform: 0 }) }
}

pub(super) fn dock() -> Head {
    let mut h = head(
        "DVI-I-1",
        vec![m(1920, 1080, 144_000, false), m(1920, 1080, 120_000, false), m(1920, 1080, 60_000, true), m(1280, 720, 100_000, false)],
        Some(2),
    );
    h.displaylink = true;
    h
}
