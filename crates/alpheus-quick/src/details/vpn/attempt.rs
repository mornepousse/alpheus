//! `Attempt`, a VPN connection under way, followed by the panel until it ends.
//!
//! Never: write a file, run a command, read a clock (the caller passes `now`), log a profile, or panic.
//! See: docs/features/quick-settings.md, docs/decisions.md ("A VPN attempt lives in the panel only, and
//!   taking a profile down is no attempt")

use super::outcome::Outcome;
use super::{ACTIVATED, ACTIVATING, DEACTIVATED, DEACTIVATING, active_state};
use crate::details::wifi::ACTIVATION_BOUND;
use crate::details::wifi::NM_GONE;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use std::time::Instant;

/// Why an attempt failed, as the one log line says it: fixed phrases, never a name or a uuid.
const ACTIVATION_FAILED: &str = "the activation failed";
const NEEDS_SECRET: &str = "the connection may need a secret";
const NO_ANSWER: &str = "no answer in 20 s";
const STILL_ACTIVATING: &str = "still activating after 60 s";
const PROFILE_GONE: &str = "the profile went away";

/// A connection under way (`nmcli connection up`), followed by the panel until it ends. See
/// docs/decisions.md, "A VPN attempt lives in the panel only, and taking a profile down is no
/// attempt".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    pub uuid: String,
    /// Enter, when it began.
    pub started: Instant,
    /// No word by then: failed (or, still activating, ACTIVATION_BOUND from `started`).
    pub until: Instant,
    /// An activating state was seen: leaving it for anything but activated is a failure.
    pub activating: bool,
    /// The profile asks for a secret at connection time: a failure says so.
    pub asks: bool,
}

impl Attempt {
    /// A failure, with the reason that says a secret may be missing when the profile asks for one.
    fn failure(&self) -> Outcome {
        Outcome::Failed(if self.asks { NEEDS_SECRET } else { ACTIVATION_FAILED })
    }

    /// NetworkManager's word: no state, or no profile, ends it; activated is done; activating is
    /// noted; deactivating or deactivated, or, once it was activating, no active connection at all,
    /// is a failure.
    pub fn observe(&mut self, state: Option<&VpnState>) -> Outcome {
        let Some(state) = state else { return Outcome::Gone(NM_GONE) };
        if !state.profiles.iter().any(|p| p.uuid == self.uuid) {
            return Outcome::Gone(PROFILE_GONE);
        }
        match active_state(state, &self.uuid) {
            Some(ACTIVATED) => Outcome::Connected,
            Some(ACTIVATING) => {
                self.activating = true;
                Outcome::Waiting
            }
            Some(DEACTIVATING | DEACTIVATED) => self.failure(),
            None if self.activating => self.failure(),
            _ => Outcome::Waiting,
        }
    }

    /// The clock: before `until`, nothing; no word by then, failed; still activating, a slow
    /// connection: the deadline moves to ACTIVATION_BOUND from its start, and there it ends.
    pub fn expired(&mut self, state: Option<&VpnState>, now: Instant) -> Outcome {
        if self.until > now {
            return Outcome::Waiting;
        }
        if self.still_activating(state) {
            let bound = self.started + ACTIVATION_BOUND;
            if now < bound {
                self.until = bound;
                return Outcome::Waiting;
            }
            return Outcome::Failed(STILL_ACTIVATING);
        }
        Outcome::Failed(NO_ANSWER)
    }

    /// The profile's active connection is activating in `state`.
    fn still_activating(&self, state: Option<&VpnState>) -> bool {
        match state {
            Some(state) => active_state(state, &self.uuid) == Some(ACTIVATING),
            None => false,
        }
    }
}
