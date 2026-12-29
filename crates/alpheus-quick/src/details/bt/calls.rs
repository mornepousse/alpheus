//! The Bluetooth actions on a device, followed call by call.
//!
//! They are started by Enter or the forget question, then followed through BlueZ's answers.
//!
//! Never: run a command, put a device in a log line, or panic. Same guardrails as `mod.rs`.

use super::step::Step;
use super::{Bt, CALL_DEADLINE, UNKNOWN_OBJECT, orders};
use crate::panel::question::Question;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::launch::confirm::{self, ConfirmStep};
use alpheus_common::backends::bluetooth::rules::{connect_after_pairing, connect_already_done};
use alpheus_sources::bluetooth::act::act_call::ActCall;
use alpheus_sources::bluetooth::act::act_error::ActError;
use std::time::Instant;

impl Bt {
    /// A just-started action with no deadline and no code gets its `CALL_DEADLINE` from `now`. The
    /// power toggle needs this: it starts an action without a clock (`toggle`).
    pub(crate) fn arm(&mut self, now: Instant) {
        if self.code.is_some() {
            return;
        }
        let Some(a) = self.action.as_mut() else { return };
        if a.deadline.is_none() {
            a.deadline = Some(now + CALL_DEADLINE);
        }
    }

    /// Enter (or a left press) on the selected device, no action running: a connected one
    /// disconnects, a paired one connects, a nearby one pairs.
    pub fn enter(&mut self, now: Instant) -> QuickAction {
        if self.action.is_some() {
            return QuickAction::Nothing;
        }
        let devices = self.devices();
        let Some(selected) = self.selected.as_ref() else { return QuickAction::Nothing };
        let Some(d) = devices.iter().find(|d| &d.path == selected) else { return QuickAction::Nothing };
        let device = d.path.clone();
        let (step, call) = if d.connected {
            (Step::Disconnect, ActCall::Disconnect { device: device.clone() })
        } else if d.paired {
            (Step::Connect, ActCall::Connect { device: device.clone() })
        } else {
            (Step::Pair, ActCall::Pair { device: device.clone() })
        };
        QuickAction::Bluetooth(vec![self.start(Some(device), step, call, Some(now))])
    }

    /// The selected device's forget question (Delete, a right press): only on a paired device, with
    /// no action running (a nearby device cannot be forgotten). The question lasts
    /// `confirm::CONFIRM`.
    pub(super) fn ask_forget(&self, confirm: &mut Option<(Question, Instant)>, now: Instant) -> QuickAction {
        let Some(p) = self.selected.clone() else { return QuickAction::Nothing };
        let paired = self.view.as_ref().is_some_and(|v| v.paired.iter().any(|e| e.path == p));
        if self.action.is_some() || !paired {
            return QuickAction::Nothing;
        }
        *confirm = Some((Question::Forget(p), now + confirm::CONFIRM));
        QuickAction::Redraw
    }

    /// Enter, or a left press, on the selected device: the forget question's second activation when
    /// it asks about this device (from `CONFIRM_AFTER` to `CONFIRM`), else `enter`.
    pub(super) fn activate(&mut self, confirm: &mut Option<(Question, Instant)>, now: Instant) -> QuickAction {
        // The question is open when it names the selected device and has not run out.
        let asked = match (confirm.as_ref(), &self.selected) {
            (Some((Question::Forget(q), until)), Some(p)) => q == p && now < *until,
            _ => false,
        };
        if !asked {
            *confirm = None;
            return self.enter(now);
        }
        let (Some(device), Some(adapter)) = (self.selected.clone(), self.adapter().map(|a| a.path.clone())) else {
            return QuickAction::Nothing;
        };
        match confirm::ask(confirm, Question::Forget(device.clone()), now) {
            ConfirmStep::Wait => QuickAction::Nothing,
            ConfirmStep::Ask => QuickAction::Redraw,
            ConfirmStep::Run if self.action.is_some() => QuickAction::Redraw,
            ConfirmStep::Run => {
                let call = ActCall::RemoveDevice { adapter, device: device.clone() };
                QuickAction::Bluetooth(vec![self.start(Some(device), Step::Forget, call, Some(now))])
            }
        }
    }

    /// The answer to `call` (the acting connection's `BtEvent::Answer`): the action's next step,
    /// its end, or its failure; the log line to write, if any (never a device in it).
    pub fn answered(&mut self, call: &ActCall, result: Result<(), ActError>, now: Instant) -> (QuickAction, Option<String>) {
        let running = match self.action.as_ref() {
            Some(a) if &a.call == call => Some(a),
            _ => None,
        };
        let Some(a) = running else {
            // Not the action's: discovery failing is logged once, never retried.
            return match (call, result) {
                (ActCall::StartDiscovery { .. }, Err(ActError::Remote(why))) => {
                    (QuickAction::Nothing, Some(format!("quick: bluetooth {} failed ({why})", call.word())))
                }
                _ => (QuickAction::Nothing, None),
            };
        };
        let step = a.step;
        // An answer is a success, or `AlreadyConnected` to a connect (`connect_already_done`: a Bluetooth LE
        // device is often connected by the pairing itself).
        let success = match &result {
            Ok(()) => true,
            Err(ActError::Remote(why)) => connect_already_done(why) && matches!(step, Step::Connect | Step::ConnectAfterPair),
            Err(ActError::Gone) => false,
        };
        if !success {
            // A BlueZ error shows `failed` and logs its name. A vanished object (`UNKNOWN_OBJECT`) or
            // a connection that went (`Gone`) ends the action silently: no `failed`, no line.
            return match result {
                Err(ActError::Remote(why)) if why != UNKNOWN_OBJECT => {
                    let v = self.finish(false, Some(now));
                    (orders(v), Some(format!("quick: bluetooth {} failed ({why})", call.word())))
                }
                _ => (orders(self.finish(false, None)), None),
            };
        }
        let device = a.device.clone();
        let mut v = Vec::new();
        let next = match (step, device) {
            (Step::Pair, Some(d)) => {
                v = self.end_code();
                Some((Step::Trust, ActCall::Trusted { device: d }))
            }
            (Step::Trust, Some(d)) if connect_after_pairing(self.connected(&d)) => {
                Some((Step::ConnectAfterPair, ActCall::Connect { device: d }))
            }
            _ => None,
        };
        if let Some((step, call)) = next {
            let device = self.action.as_ref().and_then(|a| a.device.clone());
            v.push(self.start(device, step, call, Some(now)));
            (QuickAction::Bluetooth(v), None)
        } else {
            self.action = None;
            (QuickAction::Redraw, None)
        }
    }

    /// Whether the view shows the device at `path` connected.
    fn connected(&self, path: &str) -> bool {
        self.view.as_ref().is_some_and(|v| v.paired.iter().chain(&v.nearby).any(|e| e.path == path && e.connected))
    }
}
