//! The quick panel's VPN: the row, the list of profiles behind it and the connection attempt (the pure
//! half).
//!
//! Never: write a file, run a command, start a thread, arm a timer, read a clock, build a command
//!   beyond `nmcli connection up|down uuid` and `vpn_more`, log a profile, or panic.
//! See: docs/features/quick-settings.md, docs/decisions.md ("alpheus never handles a VPN secret")

use crate::details::wifi::CONNECT_TIMEOUT;
use crate::panel::quick::FAILED_TAG;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::launch::confirm;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_sources::network::vpn::vpn_profile::VpnProfile;
use alpheus_sources::network::vpn::vpn_scope::VpnScope;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_vocab::quick::failed_shown::FAILED_SHOWN;
use std::time::Instant;

pub mod attempt;
mod detail;
pub mod listed;
pub mod outcome;
pub mod pick;

use attempt::Attempt;
use listed::Listed;
use outcome::Outcome;
use pick::Pick;

/// The most profiles the detail lists.
pub const PROFILES_MAX: usize = 16;
/// The row's value: at most this many cells of the active profile's name.
pub const VALUE_CELLS: u16 = 16;
/// `md-shield-lock` (Nerd Font's Material Design set): a WireGuard profile's glyph in the detail.
pub const WIREGUARD: char = '\u{f099d}';
/// NMActiveConnectionState 1, 2, 3 and 4: activating, activated, deactivating, deactivated.
pub const ACTIVATING: u32 = 1;
pub const ACTIVATED: u32 = 2;
pub const DEACTIVATING: u32 = 3;
pub const DEACTIVATED: u32 = 4;

/// The panel's VPN, one field of `Quick`: dropped whole with the panel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Vpn {
    /// The D-Bus thread's last reading; None: not read, or NetworkManager gone.
    pub state: Option<VpnState>,
    /// The detail shows in place of the rows.
    pub open: bool,
    pub pick: Pick,
    /// The detail opened before the first state (`--quick vpn`): its header reads `…` and the detail
    /// stays until a state arrives; a state without a profile then lets it go.
    pub awaiting: bool,
    /// The connection under way.
    pub attempt: Option<Attempt>,
    /// The profile whose attempt failed, shown `failed` until that instant.
    pub failed: Option<(String, Instant)>,
}

/// How far along an active connection's state is: the lower, the more advanced. Activated comes
/// before activating, then deactivating, then deactivated, then anything else.
fn advance_rank(state: u32) -> u8 {
    match state {
        ACTIVATED => 0,
        ACTIVATING => 1,
        DEACTIVATING => 2,
        DEACTIVATED => 3,
        _ => 4,
    }
}

/// The state of `uuid`'s active connection, if it has one. Several (a down then an up: the old one
/// may still be listed, deactivated, beside the new): the most advanced, so a stale entry no longer
/// fails a fresh attempt once the new entry is listed. Known limit: a snapshot holding only the stale
/// deactivated entry still fails the attempt at once. See docs/decisions.md, "Several active connections for one VPN profile
/// count by the most advanced state".
pub(super) fn active_state(state: &VpnState, uuid: &str) -> Option<u32> {
    state.active.iter().filter(|a| a.uuid == uuid).map(|a| a.state).min_by_key(|s| advance_rank(*s))
}

/// 1, 2 or 3: a connection that is activating, activated or deactivating (it sorts first in the
/// detail).
fn is_active(state: Option<u32>) -> bool {
    matches!(state, Some(ACTIVATING..=DEACTIVATING))
}

impl Vpn {
    /// The row shows: NetworkManager has at least one VPN or WireGuard profile.
    pub fn shows(&self) -> bool {
        self.state.as_ref().is_some_and(|s| !s.profiles.is_empty())
    }

    /// The row's value: `failed` for `FAILED_SHOWN` after any failed attempt, including one started
    /// by Space on the row, else the first activated profile's name (16 cells), `…` while
    /// one is under way (activating or deactivating, from the state itself: see docs/decisions.md,
    /// "A VPN attempt lives in the panel only, and taking a profile down is no attempt"), else `off`.
    pub fn value(&self) -> String {
        if self.failed.is_some() {
            return FAILED_TAG.into();
        }
        let listed = self.listed();
        if let Some(p) = listed.iter().find(|p| p.state == Some(ACTIVATED)) {
            return truncate(&p.label, VALUE_CELLS);
        }
        if listed.iter().any(|p| matches!(p.state, Some(ACTIVATING | DEACTIVATING))) { "…".into() } else { "off".into() }
    }

    /// Every profile in the detail's order: active ones first, then by name (case ignored), then
    /// uuid.
    fn sorted(&self) -> Vec<Listed> {
        let Some(state) = &self.state else { return Vec::new() };
        let mut l: Vec<Listed> = state
            .profiles
            .iter()
            .map(|p| Listed { uuid: p.uuid.clone(), label: p.name.clone(), kind: p.kind, state: active_state(state, &p.uuid) })
            .collect();
        l.sort_by_cached_key(|p| (!is_active(p.state), p.label.to_lowercase(), p.uuid.clone()));
        l
    }

    /// The profiles the detail lists: `sorted`, cut to `PROFILES_MAX`.
    pub fn listed(&self) -> Vec<Listed> {
        let mut l = self.sorted();
        l.truncate(PROFILES_MAX);
        l
    }

    /// The profile `uuid` in the last state read, if there is one.
    fn profile(&self, uuid: &str) -> Option<&VpnProfile> {
        let state = self.state.as_ref()?;
        state.profiles.iter().find(|p| p.uuid == uuid)
    }

    /// When the profile `uuid` was last activated (NetworkManager's `connection.timestamp`); 0 when
    /// it is not known.
    fn last_used(&self, uuid: &str) -> u64 {
        match self.profile(uuid) {
            Some(p) => p.last_used,
            None => 0,
        }
    }

    /// Space on the row: the first activating or activated profile goes down, else the last used one
    /// comes up. Nothing while an attempt runs. See docs/decisions.md, "Space on the VPN row takes
    /// the active profile down, else brings the last used one up".
    pub fn toggle(&mut self, now: Instant) -> QuickAction {
        if self.attempt.is_some() {
            return QuickAction::Nothing;
        }
        // Every profile read, not only the 16 the detail lists.
        let all = self.sorted();
        let mut target = all.iter().find(|p| matches!(p.state, Some(ACTIVATING | ACTIVATED)));
        if target.is_none() {
            // The first of the most recently used: a later profile takes over only when strictly
            // more recent, so a tie keeps the first in the detail's order.
            for p in &all {
                let more_recent = match target {
                    Some(best) => self.last_used(&p.uuid) > self.last_used(&best.uuid),
                    None => true,
                };
                if more_recent {
                    target = Some(p);
                }
            }
        }
        match target {
            Some(p) => self.act(&p.uuid.clone(), p.state, now),
            None => QuickAction::Nothing,
        }
    }

    /// Enter on a listed profile: down when activating or activated, nothing while deactivating or
    /// during an attempt (one at a time), else the attempt begins and `connection up` runs.
    pub fn enter(&mut self, uuid: &str, now: Instant) -> QuickAction {
        let Some(p) = self.listed().into_iter().find(|p| p.uuid == uuid) else { return QuickAction::Nothing };
        self.act(uuid, p.state, now)
    }

    /// `connection down` or `up` on `uuid` in `state`; one attempt at a time.
    fn act(&mut self, uuid: &str, state: Option<u32>, now: Instant) -> QuickAction {
        if self.attempt.is_some() {
            return QuickAction::Nothing;
        }
        match state {
            Some(ACTIVATING | ACTIVATED) => {
                QuickAction::Run { argv: alpheus_common::radios::quick_argv::vpn_argv(uuid, false), what: "vpn down".into() }
            }
            Some(DEACTIVATING) => QuickAction::Nothing,
            _ => {
                let asks = match self.profile(uuid) {
                    Some(p) => p.asks,
                    None => false,
                };
                self.attempt =
                    Some(Attempt { uuid: uuid.to_string(), started: now, until: now + CONNECT_TIMEOUT, activating: false, asks });
                self.failed = None;
                QuickAction::Run { argv: alpheus_common::radios::quick_argv::vpn_argv(uuid, true), what: "vpn up".into() }
            }
        }
    }

    /// Enter, →, a click on the row: the detail, on the first profile listed.
    pub fn open_detail(&mut self) -> QuickAction {
        self.open = true;
        self.pick = match self.listed().into_iter().next() {
            Some(p) => Pick::Profile(p.uuid),
            None => Pick::None,
        };
        QuickAction::Redraw
    }

    /// Back to the rows.
    pub fn close_detail(&mut self) {
        self.open = false;
        self.awaiting = false;
        self.pick = Pick::None;
    }

    /// What the D-Bus thread is to read for the open panel: the detail's lists while it is open, or
    /// while an attempt runs.
    pub fn scope(&self) -> VpnScope {
        if self.open || self.attempt.is_some() { VpnScope::Detail } else { VpnScope::Row }
    }

    /// The D-Bus thread's state: kept, and the attempt followed. Returns why when the attempt
    /// failed or went (for the log).
    pub fn set_state(&mut self, state: Option<VpnState>, now: Instant) -> Option<&'static str> {
        // The uuids listed before the change, in order, so the pick can move to a neighbour when its
        // own profile goes.
        let before: Vec<String> = if self.open { self.listed().into_iter().map(|p| p.uuid).collect() } else { Vec::new() };
        self.state = state;
        self.pick_neighbour(&before);
        // `?` after an `Option` ends the function with `None` when there is nothing: no attempt,
        // nothing to follow.
        let outcome = self.attempt.as_mut()?.observe(self.state.as_ref());
        self.end(outcome, now)
    }

    /// The picked profile went from the list (`before`, in its order): the pick moves to the one
    /// below it that is still listed, else the one above; none left, nothing picked (`fit` decides).
    fn pick_neighbour(&mut self, before: &[String]) {
        let Pick::Profile(picked) = &self.pick else { return };
        let now: Vec<String> = self.listed().into_iter().map(|p| p.uuid).collect();
        if now.contains(picked) {
            return;
        }
        let Some(at) = before.iter().position(|u| u == picked) else { return };
        // The profiles that followed it, then those before it nearest first.
        let neighbour = before[at + 1..].iter().chain(before[..at].iter().rev()).find(|u| now.contains(u));
        if let Some(u) = neighbour {
            self.pick = Pick::Profile(u.clone());
        }
    }

    /// At `now`: the attempt's deadline and the `failed` mark's end. Returns why the attempt failed
    /// and whether anything changed to redraw.
    pub fn due(&mut self, now: Instant) -> (Option<&'static str>, bool) {
        let mut why = None;
        if let Some(attempt) = self.attempt.as_mut() {
            let outcome = attempt.expired(self.state.as_ref(), now);
            why = self.end(outcome, now);
        }
        let redraw = confirm::expire(&mut self.failed, now);
        (why, redraw || why.is_some())
    }

    /// An attempt's outcome applied: `Failed` marks its profile `failed` for FAILED_SHOWN, `Gone`
    /// marks nothing (and clears an old mark); both end it.
    fn end(&mut self, outcome: Outcome, now: Instant) -> Option<&'static str> {
        match outcome {
            Outcome::Waiting => None,
            Outcome::Connected => {
                self.attempt = None;
                None
            }
            Outcome::Gone(why) => {
                self.attempt = None;
                self.failed = None;
                Some(why)
            }
            Outcome::Failed(why) => {
                if let Some(a) = self.attempt.take() {
                    self.failed = Some((a.uuid, now + FAILED_SHOWN));
                }
                Some(why)
            }
        }
    }

    /// The attempt's deadline or the `failed` mark's end, whichever first.
    pub fn deadline(&self) -> Option<Instant> {
        // The two candidates as `Option`s: `flatten` drops the empty one, `min` takes the first due
        // (and is `None` when there is none).
        [self.attempt.as_ref().map(|a| a.until), self.failed.as_ref().map(|(_, at)| *at)].into_iter().flatten().min()
    }

    /// The attempt's nmcli was never started (not found): it ends at once, no `failed` mark (the
    /// log says why).
    pub fn never_started(&mut self) {
        self.attempt = None;
    }
}
