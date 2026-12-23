//! Smart audio: a Bluetooth headset that was the default sink leaves, the players that play are
//! paused; it comes back within ten minutes, the ones still paused where alpheus left them play
//! again. Pure: the glue reads the sound state and the players and sends the orders.
//!
//! Pauses only when the headset is really gone, never when the default is switched by hand to another
//! output while it is still connected.
//!
//! Never: log an address or a player; keep anything past a restart; resume what the user touched
//! (its status or title changed more than alpheus's own pause did); set the default sink (that is
//! WirePlumber's job); run a timer (the window is checked when the headset comes back).
//! See: docs/features/auto.md

use alpheus_sources::session::players::Players;
use alpheus_sources::session::players::status::Status;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::vocab::Control;
use std::time::{Duration, Instant};

/// How long after it left a headset's return still resumes the players.
const RESUME_WINDOW: Duration = Duration::from_secs(10 * 60);

/// The Bluetooth address of a PipeWire output node, `bluez_output.AA_BB_CC_DD_EE_FF.<anything>`,
/// the hex digits in either case. Any other node gives `None`.
pub fn bt_address(node: &str) -> Option<[u8; 6]> {
    let rest = node.strip_prefix("bluez_output.")?;
    let (address, after) = (rest.get(..17)?, rest.get(17..)?);
    if !after.starts_with('.') {
        return None;
    }
    let mut out = [0u8; 6];
    let mut parts = address.split('_');
    for byte in &mut out {
        let part = parts.next().filter(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))?;
        *byte = u8::from_str_radix(part, 16).ok()?;
    }
    parts.next().is_none().then_some(out)
}

/// The Bluetooth address of the default sink, if it is one.
fn default_address(s: &SoundState) -> Option<[u8; 6]> {
    s.sink_name.as_ref().and_then(|n| bt_address(&n.node))
}

/// Whether the headset of `address`, which was the default, is really gone: its node went (the
/// default names none) or the batch that moved the default removed it. A default switched by hand
/// while the headset is connected is neither.
fn gone(s: &SoundState, address: &[u8; 6]) -> bool {
    s.sink_name.is_none() || s.departed.as_deref().and_then(bt_address).as_ref() == Some(address)
}

/// What was paused when the headset left.
#[derive(Debug)]
struct Held {
    address: [u8; 6],
    at: Instant,
    /// Each paused player's unique name and its `touched` count just before alpheus paused it.
    players: Vec<(String, u32)>,
}

/// The machine of smart audio.
#[derive(Debug, Default)]
pub struct HeadsetPause {
    /// The default sink's address, while it is a Bluetooth one.
    sink: Option<[u8; 6]>,
    held: Option<Held>,
}

impl HeadsetPause {
    pub fn new() -> HeadsetPause {
        HeadsetPause::default()
    }

    /// Whether `sound` has anything to do with this state: the default's Bluetooth address moved, or
    /// the source went down with something remembered. A volume drag does not, so the glue reads the
    /// players only when it does.
    pub fn moves(&self, s: Option<&SoundState>) -> bool {
        match s {
            None => self.sink.is_some() || self.held.is_some(),
            Some(s) => default_address(s) != self.sink,
        }
    }

    /// The sound state (None: the sound source is down) and the players now; the pause or play
    /// orders, each for one player's unique name.
    pub fn sound(&mut self, s: Option<&SoundState>, players: &Players, now: Instant) -> Vec<(String, Control)> {
        // The sound source down says nothing of the headset: what was held is forgotten.
        let Some(s) = s else {
            self.sink = None;
            self.held = None;
            return Vec::new();
        };
        let current = default_address(s);
        let before = std::mem::replace(&mut self.sink, current);
        if before == current {
            return Vec::new();
        }
        // A Bluetooth address that became the default resumes first, with what was held before this
        // departure; then a headset that really went is paused and held.
        let mut orders = current.map(|address| self.back(address, players, now)).unwrap_or_default();
        if let Some(address) = before.filter(|a| gone(s, a)) {
            orders.extend(self.left(address, players, now));
        }
        orders
    }

    /// The default left a Bluetooth address: every player that plays is paused and remembered. The
    /// second PipeWire signal of the same departure finds nothing playing, and keeps the memory.
    fn left(&mut self, address: [u8; 6], players: &Players, now: Instant) -> Vec<(String, Control)> {
        // A player that cannot pause is left alone: it would be played again after a hand pause.
        let playing: Vec<&alpheus_sources::session::players::player::Player> =
            players.shown().filter(|p| p.status == Status::Playing && p.can(Control::Pause)).collect();
        if playing.is_empty() {
            return Vec::new();
        }
        let held = Held { address, at: now, players: playing.iter().map(|p| (p.unique.clone(), p.touched)).collect() };
        let orders = playing.iter().map(|p| (p.unique.clone(), Control::Pause)).collect();
        self.held = Some(held);
        orders
    }

    /// A Bluetooth address became the default: the same one inside the window resumes what is
    /// still as alpheus left it; any other, or a late one, forgets.
    fn back(&mut self, address: [u8; 6], players: &Players, now: Instant) -> Vec<(String, Control)> {
        let Some(held) = self.held.take() else { return Vec::new() };
        if held.address != address || now.saturating_duration_since(held.at) > RESUME_WINDOW {
            return Vec::new();
        }
        held.players
            .into_iter()
            .filter(|(unique, touched)| {
                // The +1 is the echo of alpheus's own pause: any other change is the user's.
                players.get(unique).is_some_and(|p| p.status == Status::Paused && p.touched <= touched + 1)
            })
            .map(|(unique, _)| (unique, Control::Play))
            .collect()
    }
}

#[cfg(test)]
mod tests;
