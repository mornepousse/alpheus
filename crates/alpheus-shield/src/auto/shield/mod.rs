//! Automatic Shield: an untrusted Wi-Fi turns Shield on; a trusted network or a cable turns it off,
//! but only when alpheus turned it on. Pure: the glue reads the flag, runs the switch and tells what
//! happened.
//!
//! Never: turn off what the user turned on; turn on again, on one connection, what the user turned
//! off or what failed or was cancelled (a password prompt); judge while Shield's state is unknown;
//! keep an SSID (the uplink only carries the verdict).
//! See: docs/features/auto.md

use alpheus_sources::network::uplink::Uplink;

/// The machine of automatic Shield.
#[derive(Debug, Default)]
pub struct AutoShield {
    /// The last uplink that was a link (never `Offline`), judged again when Shield's state is known.
    last: Option<Uplink>,
    /// The active connection a switch was last tried on or found Shield on for: not tried again.
    attempted: Option<u32>,
    /// An order to turn Shield on was given and its flag was not seen yet.
    ordered: bool,
    /// The flag appeared after alpheus's own order: alpheus may turn it off.
    ours: bool,
    /// The last order given, to take back if it could not be tried (`busy`).
    last_order: Option<bool>,
}

impl AutoShield {
    pub fn new() -> AutoShield {
        AutoShield::default()
    }

    /// A reading of the uplink; `shield` is Shield's state (None: unknown). The order, if any:
    /// `Some(true)` on, `Some(false)` off.
    pub fn uplink(&mut self, u: Uplink, shield: Option<bool>) -> Option<bool> {
        if u != Uplink::Offline {
            self.last = Some(u);
        }
        self.judge(shield)
    }

    /// Shield's state changed or became known: the last uplink is judged again.
    pub fn shield_state(&mut self, shield: Option<bool>) -> Option<bool> {
        self.judge(shield)
    }

    /// A flag edge, whoever caused it. One that follows alpheus's own order makes Shield ours; any
    /// other is the user's, and an off edge ends what alpheus held.
    pub fn edge(&mut self, on: bool) {
        self.ours = on && self.ordered;
        self.ordered = false;
    }

    /// The switch failed, was cancelled or was not started: nothing is ours, and the connection is
    /// not tried again (its number was kept when the order was given).
    pub fn refused(&mut self) {
        self.ordered = false;
    }

    /// The last order could not even be tried (another Shield command held the slot): it is taken
    /// back, so the next judgement gives it again.
    pub fn busy(&mut self) {
        match self.last_order.take() {
            Some(true) => {
                self.ordered = false;
                self.attempted = None;
            }
            Some(false) => self.ours = true,
            None => {}
        }
    }

    fn judge(&mut self, shield: Option<bool>) -> Option<bool> {
        let (on, last) = (shield?, self.last?);
        match last {
            // No second `on` while one waits for its flag (a password prompt can stay open): it would
            // meet the held slot, and taking it back would lose the first order's.
            Uplink::Wifi { id, trusted: false } if self.attempted != Some(id) && !self.ordered => {
                self.attempted = Some(id);
                // Already on: not ours, and not to be turned on again if the user turns it off here.
                (!on).then(|| {
                    self.ordered = true;
                    self.last_order = Some(true);
                    true
                })
            }
            Uplink::Wifi { trusted: true, .. } | Uplink::Ethernet { .. } if self.ours && on => {
                self.ours = false;
                self.last_order = Some(false);
                Some(false)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
