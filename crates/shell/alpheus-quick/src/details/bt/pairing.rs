//! The Bluetooth pairing's codes: BlueZ's agent requests and a passkey's text.
//!
//! The requests are answered for the device being paired.
//!
//! Never: put a device in a log line, or panic. Same guardrails as `mod.rs`.

use super::code::Code;
use super::order::BtOrder;
use super::step::Step;
use super::{Bt, CALL_DEADLINE, orders};
use crate::panel::quick_action::QuickAction;
use alpheus_base::text;
use alpheus_sources::bluetooth::act::agent_id::AgentId;
use alpheus_sources::bluetooth::act::agent_reply::AgentReply;
use alpheus_sources::bluetooth::act::agent_request::AgentRequest;
use std::time::Instant;

impl Bt {
    /// The device being paired: the action's, while its step is `Pair`.
    fn pairing(&self) -> Option<&str> {
        self.action.as_ref().filter(|a| a.step == Step::Pair).and_then(|a| a.device.as_deref())
    }

    /// `code` replaces the one showing: a pending question is rejected first (its order is pushed
    /// on `v`). The action's deadline waits while a code shows (BlueZ's own pairing
    /// timeout ends it).
    fn show(&mut self, code: Code, v: &mut Vec<BtOrder>) {
        if let Some(Code::Question { id, .. }) = self.code.take() {
            v.push(BtOrder::Reply(id, AgentReply::Rejected));
        }
        self.code = Some(code);
        if let Some(a) = self.action.as_mut() {
            a.deadline = None;
        }
    }

    /// One of BlueZ's agent requests, for the device being paired only: a code shown, a
    /// code question, a code to type in (refused: `failed`), BlueZ cancelling. Anything else, or for
    /// any other device, is rejected. Every request but BlueZ's own Cancel and Release (already
    /// answered by the connection) gets its reply as a `BtOrder::Reply`.
    pub fn agent(&mut self, id: AgentId, request: AgentRequest, now: Instant) -> QuickAction {
        use AgentRequest::*;
        // A closure that captures `id` and builds the rejection; the last arm below uses it.
        let reject = || QuickAction::Bluetooth(vec![BtOrder::Reply(id, AgentReply::Rejected)]);
        let mut v = Vec::new();
        match request {
            Cancel | Release => {
                // BlueZ's own (`bt_act/mod.rs` already answered it): the code goes, the deadline runs again.
                let shown = self.code.take().is_some();
                if let Some(a) = self.action.as_mut().filter(|a| shown || a.deadline.is_none()) {
                    a.deadline = Some(now + CALL_DEADLINE);
                }
                QuickAction::Redraw
            }
            DisplayPasskey { device, passkey } if self.pairing() == Some(device.as_str()) => {
                self.show(Code::Shown { device, text: Bt::format_code(passkey) }, &mut v);
                v.push(BtOrder::Reply(id, AgentReply::Ok));
                QuickAction::Bluetooth(v)
            }
            DisplayPinCode { device, pincode } if self.pairing() == Some(device.as_str()) => {
                // Cleaned like a label, whatever handed it (the connection already cleans it).
                self.show(Code::Shown { device, text: text::clean(&pincode) }, &mut v);
                v.push(BtOrder::Reply(id, AgentReply::Ok));
                QuickAction::Bluetooth(v)
            }
            RequestConfirmation { device, passkey } if self.pairing() == Some(device.as_str()) => {
                self.show(Code::Question { device, passkey, id }, &mut v);
                orders(v)
            }
            RequestPinCode { device } | RequestPasskey { device } if self.pairing() == Some(device.as_str()) => {
                v.push(BtOrder::Reply(id, AgentReply::Rejected));
                v.extend(self.finish(true, Some(now)));
                QuickAction::Bluetooth(v)
            }
            _ => reject(),
        }
    }

    /// The six digits of a passkey, zero-padded, grouped 3+3: `482 913`.
    pub fn format_code(n: u32) -> String {
        format!("{:03} {:03}", n / 1000, n % 1000)
    }
}
