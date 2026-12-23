//! The quick panel's Bluetooth detail: what a key and a press do to the list of devices and the pairing
//! codes (the other half of `impl Bt`).
//!
//! Never: write a file, run a command, read a clock (the wiring passes `now`), put a device in a log
//!   line, or panic.
//! See: docs/features/quick-settings.md

use super::*;

impl Bt {
    /// A code question first takes the key: Enter replies OK (the action's deadline runs again),
    /// any other key rejects it and ends the pairing silently. The code question is not a
    /// forget-style question: it has no 0.4 s wait and no 3 s expiry. Otherwise: Escape or ← back to
    /// the rows; ↑ ↓ Home End over the header and the devices, never wrapping; Space on the header
    /// powers the adapter; Enter acts on the device (or confirms its forget question); Delete asks
    /// to forget it. Any key but Enter drops the forget question.
    pub fn key(&mut self, k: Key, confirm: &mut Option<(Question, Instant)>, now: Instant) -> QuickAction {
        if let Some(Code::Question { id, .. }) = self.code {
            if k == Key::Enter {
                self.code = None;
                if let Some(a) = self.action.as_mut() {
                    a.deadline = Some(now + CALL_DEADLINE);
                }
                return QuickAction::Bluetooth(vec![BtOrder::Reply(id, AgentReply::Ok)]);
            }
            let mut v = vec![BtOrder::Reply(id, AgentReply::Rejected)];
            self.code = None;
            v.extend(self.finish(true, None));
            return QuickAction::Bluetooth(v);
        }
        if k != Key::Enter {
            *confirm = None;
        }
        let devices: Vec<String> = self.devices().iter().map(|d| d.path.clone()).collect();
        // The header is entry 0 and the devices follow, so a selected device at index `i` is entry
        // `i + 1`; no selection (or one no longer listed) is the header.
        let mut at = 0;
        if let Some(p) = &self.selected
            && let Some(i) = devices.iter().position(|d| d == p)
        {
            at = i + 1;
        }
        match k {
            Key::Escape | Key::Left => return orders(self.close_detail()),
            Key::Char(' ') if self.selected.is_none() => {
                let a = self.toggle();
                self.arm(now);
                return a;
            }
            Key::Enter => return self.activate(confirm, now),
            Key::Delete => return self.ask_forget(confirm, now),
            _ => {}
        }
        // The header first: one more entry than the devices.
        let Some(to) = nav(k, Some(at), devices.len() + 1) else { return QuickAction::Nothing };
        let target = if to == 0 { None } else { devices.get(to - 1).cloned() };
        moved(&mut self.selected, target)
    }

    /// A press on a detail line: a left one on the header goes back; on a device it selects it then
    /// is Enter (the forget question's second activation there); a right one selects it and asks to
    /// forget it. While a code question shows, only the header answers. The forget question goes
    /// with a press anywhere but its own device.
    pub fn press(&mut self, line: Line, b: Button, confirm: &mut Option<(Question, Instant)>, now: Instant) -> QuickAction {
        let device = match line {
            Line::BtDevice(i) => self.devices().get(i).map(|d| d.path.clone()),
            _ => None,
        };
        // The forget question stays only on a press on its own device.
        let on_question = match (confirm.as_ref(), &device) {
            (Some((Question::Forget(q), _)), Some(p)) => q == p,
            _ => false,
        };
        if !on_question {
            *confirm = None;
        }
        if matches!(self.code, Some(Code::Question { .. })) && line != Line::BtHeader {
            return QuickAction::Nothing;
        }
        match (line, b, device) {
            (Line::BtHeader, Button::Left, _) => orders(self.close_detail()),
            (Line::BtDevice(_), Button::Left, Some(p)) => {
                let on_it = moved(&mut self.selected, Some(p));
                match self.activate(confirm, now) {
                    QuickAction::Nothing => on_it,
                    a => a,
                }
            }
            (Line::BtDevice(_), Button::Right, Some(p)) => {
                let on_it = moved(&mut self.selected, Some(p));
                if confirm.is_some() {
                    // Already asked about this device: the question stays as it is.
                    return on_it;
                }
                match self.ask_forget(confirm, now) {
                    QuickAction::Nothing => on_it,
                    a => a,
                }
            }
            _ => QuickAction::Nothing,
        }
    }
}
