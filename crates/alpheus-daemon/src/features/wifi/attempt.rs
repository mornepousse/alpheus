//! The Wi-Fi connection attempt: the field a password is typed in, and the states NetworkManager and
//! the clock walk it through to its end.
//!
//! Never: format the password or the field with `Debug`, run a command (it is handed back as a
//! `QuickAction`), read a clock, panic. Same guardrails as `mod.rs`.

use super::*;

/// What Enter does on a network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// The one the device is on: disconnect, by its active connection's uuid (None: not known).
    Connected(Option<String>),
    /// A saved profile (by uuid): whatever its SSID.
    Saved(String),
    /// No key, an SSID nmcli can take.
    Open,
    /// WPA personal, not saved: the password field.
    Secured,
    /// 802.1X, WEP, other, or an SSID that cannot be an argument: `More…` instead.
    Unsupported,
}

/// The detail's selection, kept by identity (the SSID), not by position: the list reorders as
/// signals change.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Pick {
    #[default]
    None,
    Network(Vec<u8>),
    /// The password field, under its network.
    Password,
    /// `Log in…`, above `More…`.
    Login,
    More,
}

/// The password field, under the network `ap`.
///
/// `Secret` shows no byte and cannot be copied, so `Debug` is written by hand (a fixed word for
/// the password) and the field is not `Clone`.
pub struct Field {
    /// Its network as listed when the field opened: listed still while the field waits for it.
    pub ap: AccessPoint,
    pub secret: Secret,
    /// A character did not fit: Enter is refused until Ctrl+U.
    pub overflow: bool,
    /// Since when its network is missing from the access points read: FIELD_KEPT later, the field
    /// goes.
    pub missing: Option<Instant>,
}

impl std::fmt::Debug for Field {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Field").field("ap", &self.ap).field("secret", &"…").field("overflow", &self.overflow).finish()
    }
}

/// Two fields are equal when their network and flags are; the password is never compared.
impl PartialEq for Field {
    fn eq(&self, other: &Self) -> bool {
        (&self.ap, self.overflow, self.missing) == (&other.ap, other.overflow, other.missing)
    }
}

impl Eq for Field {}

/// The panel is cloned by the tests (and by nothing else); the copy's password is typed again,
/// character by character, into a buffer and a page of its own, wiped on its own drop.
impl Clone for Field {
    fn clone(&self) -> Self {
        let mut secret = Secret::new();
        for c in std::str::from_utf8(self.secret.bytes()).unwrap_or_default().chars() {
            secret.push(c);
        }
        Field { ap: self.ap.clone(), secret, overflow: self.overflow, missing: self.missing }
    }
}

/// A connection under way, followed by the panel (`Wifi`) or, once the panel
/// closed, by `WifiFollow` in `app.rs`: it needs nothing of the panel, only the states read and the
/// clock. See docs/decisions.md, "A Wi-Fi attempt on a new network outlives the quick panel".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    pub ssid: Vec<u8>,
    /// Enter, when it began.
    pub started: Instant,
    /// No word by then: failed (or, still activating on its network, ACTIVATION_BOUND from `started`).
    pub until: Instant,
    /// An activating state was seen: leaving it for anything but activated on this SSID is a failure.
    pub activating: bool,
    /// The saved profiles' uuids when it began (None: not read): a profile that existed then is
    /// never deleted.
    pub known: Option<Vec<String>>,
    /// The profile that appeared for this SSID during the attempt.
    pub created: Option<String>,
    /// `nmcli device wifi connect` (an open network, a password), which may leave a new profile
    /// behind: followed after the panel closes. A saved network's `connection up` is not.
    pub creates: bool,
}

/// Where an attempt stands after a state or the clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Waiting,
    /// Activated on its SSID: done.
    Connected,
    /// NetworkManager (or its Wi-Fi device) went: nothing left to clean.
    Gone,
    /// Why, for the log, and the cleanup to run: its new profile, while still saved.
    Failed {
        why: &'static str,
        cleanup: Option<QuickAction>,
    },
}

/// The Wi-Fi device in `state`, if there is a state and a device.
fn device_in(state: Option<&WifiState>) -> Option<&WifiDevice> {
    // `?` after an `Option` ends the function with `None` when there is nothing.
    state?.device.as_ref()
}

/// The saved profiles in `state`: `None` when there is no device or the list was not read (it is
/// read only while the detail is open).
fn saved_in(state: Option<&WifiState>) -> Option<&Vec<SavedWifi>> {
    device_in(state)?.saved.as_ref()
}

impl Attempt {
    /// Enter on `ssid` at `now`, with `state` the last read: the saved profiles' uuids are noted
    /// (`known`), so that a profile that existed before the attempt is never taken for its own.
    pub fn new(ssid: &[u8], creates: bool, state: Option<&WifiState>, now: Instant) -> Attempt {
        let known = saved_in(state).map(|s| s.iter().map(|p| p.uuid.clone()).collect());
        Attempt { ssid: ssid.to_vec(), started: now, until: now + CONNECT_TIMEOUT, activating: false, known, created: None, creates }
    }

    /// NetworkManager's word: activated on its SSID ends it; an activating state on its SSID is
    /// noted (one on another network, an autoconnect, is not ours); failed (120), or, once ours was
    /// activating, any other state but one whose access point could not be read, is a failure;
    /// NetworkManager gone ends it. The new profile is the first saved for its SSID that was not
    /// there when it began, both lists read whole (`known` None: never one).
    pub fn observe(&mut self, state: Option<&WifiState>) -> Outcome {
        let Some(d) = device_in(state) else { return Outcome::Gone };
        if self.created.is_none()
            && let (Some(known), Some(saved)) = (&self.known, &d.saved)
        {
            self.created = saved.iter().find(|p| p.ssid == self.ssid && !known.contains(&p.uuid)).map(|p| p.uuid.clone());
        }
        // Activated on the profile it made, its access point unread: connected all the same.
        if d.state == ACTIVATED && d.active_uuid.is_some() && d.active_uuid == self.created {
            return Outcome::Connected;
        }
        let on = d.active.as_ref().map(|ap| ap.ssid == self.ssid);
        if d.state == FAILED {
            return self.failure(state, ACTIVATION_FAILED);
        }
        if d.state == ACTIVATED || ACTIVATING.contains(&d.state) {
            match on {
                Some(true) if d.state == ACTIVATED => return Outcome::Connected,
                Some(true) => self.activating = true,
                // Another network took the device after ours was under way.
                Some(false) if self.activating => return self.failure(state, ACTIVATION_FAILED),
                // Its access point unread, or not ours before ours began: no word yet.
                _ => {}
            }
            return Outcome::Waiting;
        }
        if self.activating {
            return self.failure(state, ACTIVATION_FAILED);
        }
        Outcome::Waiting
    }

    /// The clock. Before `until`, nothing. At `until`, with the device still activating on this
    /// network (or on an access point not read), the activation is slow, not failed: the deadline
    /// moves to `ACTIVATION_BOUND` from the start, and there the attempt ends with nothing deleted.
    /// Otherwise no word came in time: failed, and nothing deleted either when the device was last
    /// seen activated on what may be the new profile.
    pub fn expired(&mut self, state: Option<&WifiState>, now: Instant) -> Outcome {
        if self.until > now {
            return Outcome::Waiting;
        }
        if self.still_activating(state) {
            let bound = self.started + ACTIVATION_BOUND;
            if now < bound {
                self.until = bound;
                return Outcome::Waiting;
            }
            return Outcome::Failed { why: STILL_ACTIVATING, cleanup: None };
        }
        let outcome = self.failure(state, NO_ANSWER);
        if let Outcome::Failed { why, .. } = outcome
            && self.may_be_on_its_profile(state)
        {
            return Outcome::Failed { why, cleanup: None };
        }
        outcome
    }

    /// The device is mid-activation on this attempt's network, or on an access point not read.
    fn still_activating(&self, state: Option<&WifiState>) -> bool {
        let Some(d) = device_in(state) else { return false };
        if !ACTIVATING.contains(&d.state) {
            return false;
        }
        match &d.active {
            Some(ap) => ap.ssid == self.ssid,
            None => true,
        }
    }

    /// The device is activated on what may be the profile this attempt made: its active connection
    /// is that profile, or (its uuid not read) its access point is this network's or unread. Never
    /// true when the device is shown to be on another network.
    fn may_be_on_its_profile(&self, state: Option<&WifiState>) -> bool {
        let Some(d) = device_in(state) else { return false };
        if d.state != ACTIVATED {
            return false;
        }
        match &d.active_uuid {
            Some(uuid) => self.created.as_ref() == Some(uuid),
            None => match &d.active {
                Some(ap) => ap.ssid == self.ssid,
                None => true,
            },
        }
    }

    /// Failed with `why`. The cleanup deletes the profile that appeared for this network during the
    /// attempt, only when the attempt could make one (`nmcli device wifi connect`, never a
    /// `connection up`) and while `state` still lists it (nmcli may have deleted it itself). On a
    /// state kept through another domain's outage nothing is deleted, because NetworkManager may
    /// have connected since; the log says so (`STALE`, when a profile would otherwise have been
    /// deleted).
    fn failure(&self, state: Option<&WifiState>, why: &'static str) -> Outcome {
        let mut cleanup = None;
        if self.creates
            && let Some(uuid) = &self.created
            && is_saved(state, uuid)
        {
            cleanup = Some(run(&["nmcli", "connection", "delete", "uuid", uuid], "wifi delete the failed profile"));
        }
        if cleanup.is_some() && state.is_some_and(|s| s.stale) {
            return Outcome::Failed { why: STALE, cleanup: None };
        }
        Outcome::Failed { why, cleanup }
    }
}

/// `uuid` is among the saved profiles in `state`.
fn is_saved(state: Option<&WifiState>, uuid: &str) -> bool {
    match saved_in(state) {
        Some(saved) => saved.iter().any(|p| p.uuid == uuid),
        None => false,
    }
}
