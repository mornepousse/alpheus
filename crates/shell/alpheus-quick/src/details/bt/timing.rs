//! The Bluetooth detail's part of the panel's timer: an action's deadline and the `failed` mark's
//! end.
//!
//! Never: put a device in a log line, or panic. Same guardrails as `mod.rs`.

use super::Bt;
use super::order::BtOrder;
use super::step::Step;
use alpheus_bar::launch::confirm;
use alpheus_sources::bluetooth::act::act_call::ActCall;
use std::time::Instant;

impl Bt {
    /// At `now`: the action's deadline passed (its pairing cancelled, its call forgotten, `failed`,
    /// a `(timeout)` log line), `failed` gone; and whether to repaint.
    pub fn due(&mut self, now: Instant) -> (Vec<BtOrder>, Option<String>, bool) {
        let redraw = confirm::expire(&mut self.failed, now);
        let Some(a) = self.action.as_ref() else { return (Vec::new(), None, redraw) };
        let passed = match a.deadline {
            Some(deadline) => deadline <= now,
            None => false,
        };
        if !passed {
            return (Vec::new(), None, redraw);
        }
        let log = format!("quick: bluetooth {} failed (timeout)", a.call.word());
        let mut v = Vec::new();
        if let (Step::Pair, Some(device)) = (a.step, a.device.clone()) {
            v.push(BtOrder::Call(ActCall::CancelPairing { device }));
        }
        v.extend(self.finish(true, Some(now)));
        (v, Some(log), true)
    }

    /// The earliest of the action's deadline and `failed`'s end; None: nothing to wait for.
    pub fn deadline(&self) -> Option<Instant> {
        let action_deadline = match &self.action {
            Some(a) => a.deadline,
            None => None,
        };
        // `map` changes what is inside a Some and leaves a None alone: here, the (device, end) pair
        // becomes just its end.
        let failed_end = self.failed.as_ref().map(|(_, until)| *until);
        match (action_deadline, failed_end) {
            (Some(a), Some(f)) => Some(a.min(f)),
            (Some(a), None) => Some(a),
            (None, f) => f,
        }
    }
}
