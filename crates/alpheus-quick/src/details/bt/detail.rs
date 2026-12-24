//! The Bluetooth detail opened and closed, the D-Bus thread's view followed, and the adapter's
//! power toggled.
//!
//! Never: run a command, put a device in a log line, or panic. Same guardrails as `mod.rs`.

use super::code::Code;
use super::order::BtOrder;
use super::step::Step;
use super::{Bt, orders, powered};
use crate::panel::quick::run;
use crate::panel::quick_action::QuickAction;
use alpheus_common::backends::bluetooth::rules::{PowerPlan, power_plan};
use alpheus_sources::bluetooth::act::act_call::ActCall;
use alpheus_sources::bluetooth::act::agent_reply::AgentReply;
use alpheus_sources::bluetooth::bt_scope::BtScope;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::bluetooth::bt_view::BtView;
use std::time::Instant;

impl Bt {
    /// Enter, →, a click on the row: the detail, the first device selected (the header without
    /// one); discovery starts when the adapter is powered.
    pub fn open_detail(&mut self) -> QuickAction {
        self.open = true;
        self.selected = self.devices().first().map(|d| d.path.clone());
        let adapter = match self.adapter() {
            Some(a) if a.powered => a.path.clone(),
            _ => return QuickAction::Redraw,
        };
        self.discovering = true;
        QuickAction::Bluetooth(vec![BtOrder::Call(ActCall::StartDiscovery { adapter })])
    }

    /// Back to the rows: the orders `leaving` gives.
    pub fn close_detail(&mut self) -> Vec<BtOrder> {
        self.open = false;
        self.selected = None;
        self.leaving()
    }

    /// Leaving the detail or closing the panel, in order: a pending code question rejected, a
    /// pairing cancelled and its call forgotten (the code could no longer show),
    /// discovery stopped if this open started it. Any action but a pairing's Pair step outlives the
    /// detail.
    pub fn leaving(&mut self) -> Vec<BtOrder> {
        let mut v = Vec::new();
        if let Some(Code::Question { id, .. }) = self.code.take() {
            v.push(BtOrder::Reply(id, AgentReply::Rejected));
        }
        // `take_if` takes the action out only when the test is true, and leaves it otherwise.
        if let Some(a) = self.action.take_if(|a| a.step == Step::Pair) {
            if let Some(device) = a.device {
                v.push(BtOrder::Call(ActCall::CancelPairing { device }));
            }
            v.push(BtOrder::Forget(a.call));
        }
        // `mem::take` reads the flag and sets it to false in one step; the `if let` chained after
        // the `&&` is a let chain: it runs only when the flag was set.
        if std::mem::take(&mut self.discovering)
            && let Some(a) = self.adapter()
        {
            v.push(BtOrder::Call(ActCall::StopDiscovery { adapter: a.path.clone() }));
        }
        v
    }

    /// What the D-Bus thread is to read: the detail's lists while it is open (or while an action on
    /// a device runs: a row reading would look like that device gone), the adapter while the row
    /// shows, nothing otherwise. The panel's Bluetooth tap follows this at each sync.
    pub fn scope(&self, row_shown: bool) -> BtScope {
        if self.open || self.action.as_ref().is_some_and(|a| a.device.is_some()) {
            BtScope::Detail
        } else if row_shown {
            BtScope::Row
        } else {
            BtScope::Closed
        }
    }

    /// Whether the acting connection is wanted: the detail is open, an action runs or a code shows
    /// (it lives while the detail is open or a call is in flight).
    pub fn wants_connection(&self) -> bool {
        self.open || self.action.is_some() || self.code.is_some()
    }

    /// Whether the running action is on a device that is no longer there: its adapter is off, or the
    /// device is in neither list of the view. An action on the adapter itself is never gone.
    fn action_device_gone(&self) -> bool {
        let Some(device) = self.action.as_ref().and_then(|a| a.device.as_deref()) else { return false };
        if !self.powered() {
            return true;
        }
        match &self.view {
            Some(v) => !v.paired.iter().chain(&v.nearby).any(|e| e.path == device),
            // `set_view`, the only caller, has already returned for a view of None.
            None => true,
        }
    }

    /// The D-Bus thread's view, while the panel is open. None (BlueZ lost) closes the detail, its
    /// orders dropped (the acting connection goes with BlueZ). An action whose device left both
    /// lists, or whose adapter is off, ends silently. An adapter just unblocked after `rfkill` is
    /// powered on (once no action runs); an open detail on a powered adapter discovers, once per
    /// open (power back after an outage starts it again); the first view of an open selects the
    /// first device.
    pub fn set_view(&mut self, view: Option<BtView>, now: Instant) -> QuickAction {
        let first = self.view.is_none();
        self.view = view;
        if self.view.is_none() {
            if self.open {
                let _dropped = self.close_detail();
            }
            self.discovering = false;
            return QuickAction::Redraw;
        }
        let mut v = Vec::new();
        if self.action_device_gone() {
            v.extend(self.finish(true, None));
        }
        match self.adapter().cloned() {
            Some(a) => {
                if !a.blocked && self.action.is_none() && std::mem::take(&mut self.power_after_unblock) {
                    v.push(self.start(None, Step::Power, powered(&a, true), Some(now)));
                }
                if !a.powered {
                    // BlueZ ended it: power back starts it again.
                    self.discovering = false;
                } else if self.open && !self.discovering {
                    self.discovering = true;
                    v.push(BtOrder::Call(ActCall::StartDiscovery { adapter: a.path }));
                }
            }
            None => self.discovering = false,
        }
        if self.open && first && self.selected.is_none() {
            self.selected = self.devices().first().map(|d| d.path.clone());
        }
        orders(v)
    }

    /// Space on the row: the adapter's power the other way; with rfkill holding it off,
    /// `rfkill unblock bluetooth` first. Nothing without an adapter read.
    pub fn power(&mut self, bt: &BtState) -> QuickAction {
        if *bt == BtState::Absent {
            return QuickAction::Nothing;
        }
        self.toggle()
    }

    /// The view's adapter powered the other way (the row's and the header's Space): an action until
    /// its answer (`arm` gives it its deadline); nothing while another action runs. When rfkill
    /// holds the adapter off, it hands back `rfkill unblock bluetooth` for the wiring to run instead
    /// and notes that the adapter is to be powered on once BlueZ reports it unblocked
    /// (`power_after_unblock`).
    pub(super) fn toggle(&mut self) -> QuickAction {
        let Some(a) = self.adapter().cloned() else { return QuickAction::Nothing };
        if self.action.is_some() {
            return QuickAction::Nothing;
        }
        match power_plan(!a.powered, a.blocked) {
            PowerPlan::UnblockThenOn => {
                self.power_after_unblock = true;
                run(&["rfkill", "unblock", "bluetooth"], "bluetooth unblock")
            }
            PowerPlan::Set(on) => QuickAction::Bluetooth(vec![self.start(None, Step::Power, powered(&a, on), None)]),
        }
    }
}
