//! The Wi-Fi attempt that outlives the quick panel, so a failed new profile is still deleted.
//!
//! It is held while the panel is closed, with the scope the D-Bus thread reads while it is.
//!
//! Never: hold a password (the field closed when it was sent), format a name or an SSID into a
//! log, run a command itself (the cleanup goes through `spawn_logged`, the detail's two through
//! `quick_spawn`), panic.
//!
//! See: docs/decisions.md ("A Wi-Fi attempt on a new network outlives the quick panel").

use crate::features::quick::spawn::{checked_line, spawn_logged};
use crate::features::quick::wifi::attempt::Attempt;
use crate::features::quick::wifi::outcome::Outcome;
use crate::features::quick::wifi::{NM_GONE, Wifi};
use crate::wayland::App;
use alpheus_common::exec::executor::Executor;
use alpheus_quick::panel::quick::Quick;
use alpheus_quick::panel::quick_action::QuickAction;
use alpheus_sources::network::wifi::wifi_scope::WifiScope;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_sources_dbus::nm::wifi::wifi_tap::WifiTap;
use std::time::Instant;

/// An attempt on a not-saved network that outlives the panel: followed until it ends, so a failed
/// new profile is still deleted after the panel closed (docs/decisions.md, "A Wi-Fi attempt on a new
/// network outlives the quick panel"). It holds the attempt and
/// the last Wi-Fi state it saw, nothing else (never a password: the field closed when it was sent);
/// None at rest. The hand-over (`quick_flush`, then `quick_closed`) keeps the D-Bus thread's reader
/// as it is (scope Detail, never Closed in between): a reset would read a profile it skipped before
/// as a new one.
#[derive(Debug)]
pub struct WifiFollow {
    attempt: Attempt,
    /// Read again at the timeout: is the new profile still saved?
    state: Option<WifiState>,
}

impl WifiFollow {
    /// A follower of `attempt` that has seen no state yet (the tests build one without a panel).
    #[cfg(test)]
    pub(crate) fn new(attempt: Attempt) -> WifiFollow {
        WifiFollow { attempt, state: None }
    }

    /// The panel closing on `wifi`: its attempt moved out with the state it saw, when it may leave
    /// a new profile behind and could delete it (the saved list known when it began); None
    /// otherwise (a saved network's attempt goes with the panel).
    pub fn leaving(wifi: &mut Wifi) -> Option<WifiFollow> {
        let attempt = wifi.attempt.take_if(|a| a.creates && a.known.is_some())?;
        Some(WifiFollow { attempt, state: wifi.state.take() })
    }

    /// What it needs read: the detail's lists, to see the attempt's profile appear and go.
    pub fn scope(&self) -> WifiScope {
        WifiScope::Detail
    }

    /// The attempt's timeout (moved to ACTIVATION_BOUND for a slow activation): the panel's one
    /// timer stays armed for it, and for nothing after.
    pub fn deadline(&self) -> Instant {
        self.attempt.until
    }

    /// The D-Bus thread's state, no panel open: anything but `Waiting` ends the follower (the
    /// cleanup to run, why it failed for the log).
    pub fn set_state(&mut self, state: Option<WifiState>) -> Outcome {
        self.state = state;
        self.attempt.observe(self.state.as_ref())
    }

    /// The timer, at `now`: `Failed` once the attempt timed out (its new profile deleted if still
    /// saved in the last state seen).
    pub fn due(&mut self, now: Instant) -> Outcome {
        self.attempt.expired(self.state.as_ref(), now)
    }

    /// A panel opened meanwhile takes the attempt back (no second attempt; its scope stays the
    /// detail's), and the state seen when it has none yet.
    pub fn resume(self, wifi: &mut Wifi) {
        if wifi.state.is_none() {
            wifi.state = self.state;
        }
        wifi.attempt = Some(self.attempt);
    }
}

/// The Wi-Fi the D-Bus thread follows: the wider of the open panel's (`panel`) and a follower's.
pub(crate) fn wifi_scope(panel: WifiScope, follow: Option<&WifiFollow>) -> WifiScope {
    let followed = match follow {
        Some(f) => f.scope(),
        None => WifiScope::Closed,
    };
    panel.max(followed)
}

/// The detail's rescan and connectivity check: each spawned as `Run` is (`quick_spawn`), then one repaint.
pub(crate) fn run_each(app: &mut App, each: &[(Vec<String>, String)]) {
    for (argv, what) in each {
        app.quick_spawn(argv, what);
    }
    app.quick_refresh();
}

/// The panel is gone: nothing of the Wi-Fi read or followed any more and the D-Bus thread's copy
/// dropped, unless a follower still needs it (then the tap keeps its scope, and no word is sent).
pub(crate) fn wifi_closed(tap: &WifiTap, follow: Option<&WifiFollow>) {
    tap.set(wifi_scope(WifiScope::Closed, follow));
}

/// The follower after a state or the clock: `Waiting` keeps it; any end drops it,
/// a failure (or NetworkManager gone) logged once, its new profile deleted through `exec` while
/// still saved. The log lines, never an SSID.
pub(crate) fn followed(exec: &dyn Executor, follow: &mut Option<WifiFollow>, outcome: Outcome) -> Vec<String> {
    let mut lines = Vec::new();
    match outcome {
        Outcome::Waiting => return lines,
        Outcome::Connected => {}
        Outcome::Gone => lines.push(format!("quick: wifi connection failed ({NM_GONE})")),
        Outcome::Failed { why, cleanup } => {
            lines.push(format!("quick: wifi connection failed ({why})"));
            if let Some(QuickAction::Run { argv, what }) = cleanup {
                lines.extend(checked_line(&argv, &what).map_or_else(|line| line, |argv| spawn_logged(exec, None, &argv, &what)));
            }
        }
    }
    *follow = None;
    lines
}

/// The panel `q` just opened takes back the followed attempt `f`: no second attempt. Opened on the
/// Wi-Fi (the network module, `--quick wifi`), the detail opens at once from the state the follower
/// carried, since no word of the D-Bus thread is coming (its scope did not change). The action to
/// take: the detail's rescan, else a repaint.
pub(crate) fn resumed(q: &mut Quick, f: WifiFollow) -> QuickAction {
    f.resume(&mut q.wifi);
    q.resumed_wifi_focus().unwrap_or(QuickAction::Redraw)
}
