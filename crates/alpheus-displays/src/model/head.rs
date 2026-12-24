//! `Head`, one output as the protocol reports it, and its conversion to the shared `Output`.

use super::head_mode::{HeadMode, sane, to_mode};
use alpheus_common::displays::active::Active;
use alpheus_common::displays::mode::Mode;
use alpheus_common::displays::output::Output;
use alpheus_common::displays::scale::Scale;

/// DisplayLink docks cannot drive more than this (millihertz).
pub const DISPLAYLINK_MAX_MHZ: i32 = 120_000;
/// Modes kept per head; the rest are ignored.
pub const MAX_MODES: usize = 256;

#[derive(Debug, Clone, PartialEq)]
pub struct Head {
    /// Connector.
    pub name: String,
    pub description: String,
    pub make: String,
    pub model: String,
    pub serial: String,
    pub enabled: bool,
    pub modes: Vec<HeadMode>,
    /// Index into `modes`.
    pub current: Option<usize>,
    pub x: i32,
    pub y: i32,
    pub scale: f64,
    pub transform: u8,
    pub displaylink: bool,
}

impl Head {
    /// `make model serial` without the empty parts when the head reports a
    /// make or a model, else its description.
    pub fn identity(&self) -> String {
        if self.make.is_empty() && self.model.is_empty() {
            return self.description.clone();
        }
        [self.make.as_str(), self.model.as_str(), self.serial.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
    }

    pub(super) fn capped(&self, m: &HeadMode) -> bool {
        self.displaylink && m.mhz > DISPLAYLINK_MAX_MHZ
    }
}

/// The head as the shared model: modes in head order, one per `Mode`, the
/// capped ones left out; `active` from the current mode even when it is one
/// of them.
pub fn to_output(head: &Head) -> Output {
    let mut modes: Vec<Mode> = Vec::new();
    for m in head.modes.iter().filter(|m| sane(m) && !head.capped(m)) {
        let m = to_mode(m);
        if !modes.contains(&m) {
            modes.push(m);
        }
    }
    let active = head.current.and_then(|c| head.modes.get(c)).filter(|_| head.enabled).map(|m| Active {
        mode: to_mode(m),
        x: head.x,
        y: head.y,
        scale: Scale::from_f64(head.scale).unwrap_or(Scale::ONE),
        transform: head.transform,
    });
    Output {
        name: head.name.clone(),
        description: head.identity(),
        compositor_description: head.description.clone(),
        modes,
        displaylink: head.displaylink,
        active,
    }
}
