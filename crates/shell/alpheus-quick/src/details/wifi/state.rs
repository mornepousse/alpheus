//! The Wi-Fi detail's state: the radio, the detail's opening and the panel's timer.
//!
//! It follows the D-Bus thread's state; the timer covers the attempt's timeout, the `failed` mark
//! and the missing field.
//!
//! Never: write a byte of the password, run a command, panic. Same guardrails as `mod.rs`.

use super::outcome::Outcome;
use super::pick::Pick;
use super::{FIELD_KEPT, NM_GONE, Wifi};
use crate::panel::quick::argv;
use crate::panel::quick::run;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::launch::confirm;
use alpheus_sources::network::wifi::wifi_scope::WifiScope;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_vocab::quick::failed_shown::FAILED_SHOWN;
use std::time::Instant;

impl Wifi {
    /// Space on the row: the radio the other way.
    pub fn radio(&self) -> QuickAction {
        if self.enabled() { run(&["nmcli", "radio", "wifi", "off"], "wifi off") } else { run(&["nmcli", "radio", "wifi", "on"], "wifi on") }
    }

    /// Enter, →, a click on the row: the detail, with one rescan when the radio is on.
    pub fn open_detail(&mut self) -> QuickAction {
        self.open = true;
        self.pick = Pick::None;
        self.rescan_and_check()
    }

    /// The detail's opening reads: one rescan while the radio is on, one connectivity check when a
    /// portal or a limited network asks for it.
    pub fn rescan_and_check(&self) -> QuickAction {
        let rescan = self.enabled().then(|| (argv(&["nmcli", "device", "wifi", "rescan"]), "wifi rescan".to_string()));
        // In a portal or limited the user may be back from the login page: ask for one check, here and
        // never on a key (docs/features/bar.md, the network module).
        let check = self.recheck.then(|| (argv(&["nmcli", "networking", "connectivity", "check"]), "connectivity check".to_string()));
        match (rescan, check) {
            (None, None) => QuickAction::Redraw,
            (Some((argv, what)), None) => QuickAction::Run { argv, what },
            (rescan, check) => QuickAction::RunEach(rescan.into_iter().chain(check).collect()),
        }
    }

    /// Back to the rows: the field closes, its buffer wiped.
    pub fn close_detail(&mut self) {
        self.open = false;
        self.awaiting = false;
        self.searching = false;
        self.pick = Pick::None;
        self.field = None;
    }

    /// What the D-Bus thread is to read for the open panel: the detail's lists while it is open, or
    /// while an attempt runs (its new profile must be seen).
    pub fn scope(&self) -> WifiScope {
        if self.open || self.attempt.is_some() { WifiScope::Detail } else { WifiScope::Row }
    }

    /// The D-Bus thread's state (`Quick::set_wifi`): kept, the field's network looked for, and the
    /// attempt followed (`Attempt::observe`). Returns the action to run (the cleanup of a failed
    /// attempt, else a repaint) and, when the attempt failed or went, why (for the log).
    pub fn set_state(&mut self, state: Option<WifiState>, now: Instant) -> (QuickAction, Option<&'static str>) {
        self.state = state;
        self.follow_field(now);
        let Some(a) = self.attempt.as_mut() else { return (QuickAction::Redraw, None) };
        match a.observe(self.state.as_ref()) {
            Outcome::Waiting => (QuickAction::Redraw, None),
            Outcome::Connected => {
                self.attempt = None;
                (QuickAction::Redraw, None)
            }
            Outcome::Gone => {
                self.attempt = None;
                self.failed = None;
                (QuickAction::Redraw, Some(NM_GONE))
            }
            Outcome::Failed { why, cleanup } => {
                self.mark_failed(now);
                (cleanup.unwrap_or(QuickAction::Redraw), Some(why))
            }
        }
    }

    /// The attempt failed at `now`: its network shows `failed` for FAILED_SHOWN.
    fn mark_failed(&mut self, now: Instant) {
        if let Some(a) = self.attempt.take() {
            self.failed = Some((a.ssid, now + FAILED_SHOWN));
        }
    }

    /// Notes since when the open field's network is missing from what was read, so that `due` can
    /// close the field `FIELD_KEPT` later.
    fn follow_field(&mut self, now: Instant) {
        let listed = match &self.field {
            Some(f) => self.listed(&f.ap.ssid),
            None => return,
        };
        // The first look is done on `&self.field` so that `listed` can borrow all of `self`; the
        // field is changed only here, once that borrow has ended.
        if let Some(f) = self.field.as_mut() {
            f.missing = if listed { None } else { Some(f.missing.unwrap_or(now)) };
        }
    }

    /// `ssid` among the access points read, or the one the device is on.
    fn listed(&self, ssid: &[u8]) -> bool {
        self.device().is_some_and(|d| d.access_points.iter().flatten().any(|a| a.ssid == ssid))
            || self.connected().is_some_and(|a| a.ssid == ssid)
    }

    /// At `now` (the panel's one timer): the attempt timed out (the cleanup to run, why), the
    /// `failed` mark gone, the field whose network stayed away `FIELD_KEPT` closed. The third value
    /// is whether to repaint.
    pub fn due(&mut self, now: Instant) -> (Vec<QuickAction>, Option<&'static str>, bool) {
        let (mut run, mut failed, mut redraw) = (Vec::new(), None, false);
        if let Some(attempt) = self.attempt.as_mut()
            && let Outcome::Failed { why, cleanup } = attempt.expired(self.state.as_ref(), now)
        {
            self.mark_failed(now);
            run.extend(cleanup);
            (failed, redraw) = (Some(why), true);
        }
        redraw |= confirm::expire(&mut self.failed, now);
        if self.field_expired(now) {
            self.close_field();
            redraw = true;
        }
        (run, failed, redraw)
    }

    /// The open field's network has been missing from the access points read for `FIELD_KEPT`.
    fn field_expired(&self, now: Instant) -> bool {
        let Some(f) = &self.field else { return false };
        match f.missing {
            Some(since) => since + FIELD_KEPT <= now,
            None => false,
        }
    }

    /// The attempt's timeout, the `failed` mark's end or the missing field's, whichever first.
    pub fn deadline(&self) -> Option<Instant> {
        // The three candidates as `Option`s: `flatten` drops the empty ones, `min` takes the first
        // due (and is `None` when there is none).
        [
            self.attempt.as_ref().map(|a| a.until),
            self.failed.as_ref().map(|(_, at)| *at),
            self.field.as_ref().and_then(|f| f.missing).map(|at| at + FIELD_KEPT),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// The attempt's nmcli was never started (not found): it ends at once, nothing to follow or
    /// clean, no `failed` mark (the log says why).
    pub fn never_started(&mut self) {
        self.attempt = None;
    }
}
