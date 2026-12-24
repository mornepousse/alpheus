//! `Keyring`, the prompter and its bus, kept to the bus contract.

use std::time::{Duration, Instant};

use crate::card::effect::Effect;
use crate::card::wire::Wire;
use crate::prompt::input::In;
use crate::prompt::out::Out;
use crate::prompt::prompter::Prompter;

/// The prompter and its bus, kept to the bus contract.
pub struct Keyring<W: Wire> {
    pub prompter: Prompter,
    pub wire: W,
    limit: Duration,
}

impl<W: Wire> Keyring<W> {
    pub fn new(wire: W, limit: Duration) -> Keyring<W> {
        Keyring { prompter: Prompter::new(), wire, limit }
    }

    /// Reads the bus until it holds nothing, each call stepped and written in order.
    pub fn drain(&mut self, effects: &mut Vec<Effect>) {
        loop {
            let ins = self.wire.read();
            if ins.is_empty() {
                return;
            }
            let deadline = Instant::now() + self.limit;
            for input in ins {
                if matches!(input, In::Begin(_)) {
                    effects.push(Effect::Busy);
                }
                let outs = self.prompter.step(input, None);
                self.wire.write(&outs);
                effects_of(&outs, deadline, effects);
            }
        }
    }

    /// The card's answer or the deadline (`secret`: the typed password, lent by the field), then
    /// what the write pulled in.
    pub fn answer(&mut self, input: In, secret: Option<&[u8]>, effects: &mut Vec<Effect>) {
        let deadline = Instant::now() + self.limit;
        let outs = self.prompter.step(input, secret);
        self.wire.write(&outs);
        effects_of(&outs, deadline, effects);
        self.drain(effects);
    }

    /// Nothing active, so nobody waiting either.
    pub(super) fn idle(&self) -> bool {
        self.prompter.props().is_none()
    }
}

fn effects_of(outs: &[Out], deadline: Instant, effects: &mut Vec<Effect>) {
    effects.extend(outs.iter().filter_map(|o| match o {
        Out::ShowCard => Some(Effect::Show),
        Out::UpdateCard => Some(Effect::Update),
        Out::HideCard => Some(Effect::Hide),
        Out::ArmDeadline => Some(Effect::Arm(deadline)),
        Out::DisarmDeadline => Some(Effect::Disarm),
        Out::Idle => Some(Effect::Idle),
        Out::Ready { .. } | Out::Done(_) | Out::Error { .. } => None,
    }));
}
