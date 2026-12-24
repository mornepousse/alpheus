//! `Before`, what the program keeps before its first card.

use std::time::{Duration, Instant};

use crate::card::effect::Effect;

/// How long the prompter stays with nobody calling before it exits; gnome-keyring calls again
/// within milliseconds when a password was wrong, so a few seconds keep the card's process.
pub const IDLE: Duration = Duration::from_secs(5);

/// What the program keeps before its first card: the idle exit, and the card a step asked for.
pub struct Before {
    pub idle_at: Option<Instant>,
    pub deadline_at: Option<Instant>,
    pub card: bool,
}

impl Before {
    /// Started by the bus for a call on its way; with none coming, the program exits after `IDLE`.
    pub fn new(now: Instant) -> Before {
        Before { idle_at: Some(now + IDLE), deadline_at: None, card: false }
    }

    pub fn apply(&mut self, effect: Effect, now: Instant) {
        match effect {
            Effect::Show | Effect::Update => self.card = true,
            Effect::Hide => self.card = false,
            Effect::Arm(at) => self.deadline_at = Some(at),
            Effect::Disarm => self.deadline_at = None,
            Effect::Idle => self.idle_at = Some(now + IDLE),
            Effect::Busy => self.idle_at = None,
        }
    }
}
