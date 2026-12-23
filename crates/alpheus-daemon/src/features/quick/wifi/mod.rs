//! The quick panel's Wi-Fi: the row, the list of networks behind it, the keys and clicks of the
//! detail. Pure: the wiring is `quick/app/mod.rs`, the connection attempt is `attempt.rs`.
//!
//! Never:
//! - write or create a file, or make a raw system call (guardrail
//!   `the_quick_model_and_its_state_reader_only_read`);
//! - run a command, start a thread or arm a timer (guardrail `the_tray_spawns_no_thread`, through
//!   its `NO_THREAD_NOR_COMMAND` list): a command is handed back as a `QuickAction`, and the
//!   wiring arms the panel's one timer from `Quick::deadline`;
//! - format the password, a key or the field with `Debug` (guardrail
//!   `the_wifi_password_goes_to_stdin_only_and_is_wiped_after`);
//! - panic (guardrail `the_quick_panel_has_no_panicking_path`);
//! - read a clock: the caller passes `now` (no guardrail checks it).
//!
//! See: docs/features/quick-settings.md, docs/decisions.md ("A Wi-Fi attempt on a new network
//! outlives the quick panel", "The Wi-Fi password lives in one boxed buffer that is wiped").

use crate::features::quick::{FAILED_TAG, LOCK, Line, QuickAction, RUNNING_TAG, argv, moved, nav, note_row, run, text_row};
use alpheus_surface::keys::Key;
use alpheus_bar::actions::Button;
use alpheus_bar::grid::{Grid, Style, text_width, truncate};
use alpheus_bar::list;
use alpheus_bar::session;
use alpheus_base::text;
use alpheus_common::backends::WifiSecurity;
use alpheus_common::backends::network::{EnterKind, EnterView, enter_kind};
use alpheus_common::quick_argv::{WifiEnter, wifi_enter_argv};
use alpheus_config::config::QuickConfig;
use alpheus_sources::system::PortalAsk;
use alpheus_sources::system::{AccessPoint, SavedWifi, Security, WifiDevice, WifiScope, WifiState};
pub use alpheus_vocab::vocab::FAILED_SHOWN;
use std::cmp::Reverse;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::time::{Duration, Instant};

mod attempt;
mod rows;

pub use alpheus_common::quick_argv::{PROGRAM, qr_path, qr_program, share_argv};

/// Bytes a Wi-Fi password may take.
pub const CAPACITY: usize = 256;

/// The password's buffer: the common one, on a page of its own.
pub type Secret = alpheus_common::secret::Secret<CAPACITY>;
pub use attempt::{Attempt, Field, Kind, Outcome, Pick};
use rows::{SAVED_TAG, network_row, password_row};
pub use rows::{SHARE_TAG, qr_argv, tag_columns};

pub use alpheus_common::quick_argv::refused;
pub use rows::{bars, hidden, label, steps};

/// The most networks the detail lists.
pub const NETWORKS_MAX: usize = 32;
/// NMDeviceState 100: the device is activated (connected).
pub const ACTIVATED: u32 = 100;
/// The row's value: at most this many cells of the connected SSID.
pub const VALUE_CELLS: u16 = 16;
/// The row's glyphs, from Nerd Font's Material Design set: `wifi-strength-1` to `wifi-strength-4`
/// for the connected network's four signal steps.
pub const STRENGTH: [char; 4] = ['\u{f091f}', '\u{f0922}', '\u{f0925}', '\u{f0928}'];
/// `wifi-strength-outline`: the radio is on and the device is not connected.
pub const WIFI_ON: char = '\u{f092f}';
/// `wifi-strength-off-outline`: the radio is off.
pub const WIFI_OFF: char = '\u{f092e}';
/// The detail's notes, shown in place of the list.
pub const OFF_NOTE: &str = "Wi-Fi is off";
pub const SEARCHING: &str = "Searching…";
/// The detail's one line until the first state arrives (`Wifi::awaiting`).
pub const WAITING: &str = "…";
pub const NO_NETWORKS: &str = "No networks";
/// The row's value on a connected network whose SSID shows nothing.
pub const HIDDEN: &str = "hidden";
/// NMDeviceState 40 to 90, from "prepare" to "secondaries": an activation is under way.
pub const ACTIVATING: RangeInclusive<u32> = 40..=90;
/// NMDeviceState 120: the activation failed.
pub const FAILED: u32 = 120;
/// No word from NetworkManager this long after Enter: failed.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// An attempt still activating on its network at `CONNECT_TIMEOUT` waits up to this long from its
/// start, because a slow activation may outlast NetworkManager's default 45 s DHCP timeout (commit
/// b2223e0); then it ends with its profile kept.
pub const ACTIVATION_BOUND: Duration = Duration::from_secs(60);
/// How long an open password field outlives its network leaving the list: an access point that
/// aged out while the password was being typed.
pub const FIELD_KEPT: Duration = Duration::from_secs(10);
/// The password's first cell: after "Password" and two spaces.
pub const PASSWORD_AT: u16 = 13;
/// The field after a character that did not fit.
pub const TOO_LONG: &str = "too long";
/// Why an attempt failed, as the one log line says it. Fixed words, so an SSID never reaches the
/// log.
const ACTIVATION_FAILED: &str = "the activation failed";
const NO_ANSWER: &str = "no answer in 20 s";
const STILL_ACTIVATING: &str = "still activating after 60 s";
/// Why an attempt ended with NetworkManager gone. `pub(crate)`: visible inside the daemon only (the
/// VPN list ends its attempt with the same words).
pub(crate) const NM_GONE: &str = "NetworkManager went away";
/// Why an attempt failed on a state kept through another domain's outage: its profile is kept. See
/// docs/decisions.md, "A failed Wi-Fi attempt deletes its new profile only when sure".
const STALE: &str = "no fresh state since an outage";
/// Whether `what` (the short word an action carries for the log) is one of the actions that start
/// an attempt (`Wifi::enter` and `send_password` build them).
pub fn starts_attempt(what: &str) -> bool {
    what.starts_with("wifi connect")
}

/// `More…`: `wifi_more` as given, else the managed window on the network tool; then the panel
/// closes. Nothing when it is empty.
fn run_more(config: &QuickConfig) -> QuickAction {
    crate::features::quick::more::wifi(config).action("wifi more")
}

/// One row of the detail: an SSID at its strongest access point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    pub ssid: Vec<u8>,
    pub label: String,
    pub strength: u8,
    pub security: Security,
    /// The first saved profile's uuid for this SSID.
    pub saved: Option<String>,
    pub connected: bool,
}

/// The panel's Wi-Fi, one field of `Quick`: dropped whole with the panel (an attempt that must
/// outlive it is first handed to `WifiFollow`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wifi {
    /// What the D-Bus thread last read; None: nothing yet, or NetworkManager gone.
    pub state: Option<WifiState>,
    /// The detail shows in place of the rows.
    pub open: bool,
    pub pick: Pick,
    /// The detail opened before the first state (the network module, `--quick wifi`): its list reads
    /// `…` and the detail stays until a state arrives, then the first one with a device rescans.
    pub awaiting: bool,
    /// The password field, while it is open.
    pub field: Option<Field>,
    /// The connection under way.
    pub attempt: Option<Attempt>,
    /// The network whose attempt just failed, tagged `failed` until that instant.
    pub failed: Option<(Vec<u8>, Instant)>,
    /// The detail was waiting for its list (`fit` sets it): a `More…` chosen meanwhile gives way to
    /// the first network once the list arrives.
    pub searching: bool,
    /// `Log in…` shows: the network is in a portal (`fit` sets it).
    pub login: bool,
    /// Opening the detail asks for a connectivity check: portal or limited (`fit` sets it).
    pub recheck: bool,
    /// The QR program, when it is beside the daemon (set at the panel's open): the connected row
    /// then offers `share`.
    pub share: Option<PathBuf>,
}

impl Wifi {
    /// The Wi-Fi device in the last state read, if there is one.
    fn device(&self) -> Option<&WifiDevice> {
        self.state.as_ref()?.device.as_ref()
    }

    /// The row shows: a Wi-Fi device.
    pub fn shows(&self) -> bool {
        self.device().is_some()
    }

    /// The radio is on (`WirelessEnabled`); false until a state is read.
    pub fn enabled(&self) -> bool {
        self.state.as_ref().is_some_and(|s| s.enabled)
    }

    /// The network the device is on: activated, with an access point.
    pub fn connected(&self) -> Option<&AccessPoint> {
        let d = self.device()?;
        if d.state == ACTIVATED { d.active.as_ref() } else { None }
    }

    /// The row's glyph: off, the connected network's signal, or on without a connection.
    pub fn glyph(&self) -> char {
        // The first arm has no pattern to test: its guard, the radio being off, comes before the
        // connected network is looked at.
        match self.connected() {
            _ if !self.enabled() => WIFI_OFF,
            Some(ap) => STRENGTH[steps(ap.strength) - 1],
            None => WIFI_ON,
        }
    }

    /// The row's value: the connected SSID, "on" or "off".
    pub fn value(&self) -> String {
        // The radio off comes first, as in `glyph`.
        match self.connected() {
            _ if !self.enabled() => "off".into(),
            Some(ap) if hidden(&ap.ssid) => HIDDEN.into(),
            Some(ap) => truncate(&label(&ap.ssid), VALUE_CELLS),
            None => "on".into(),
        }
    }

    /// The detail's networks: one per SSID, at its strongest access point;
    /// the connected network is included even when the list misses it, and so is the open field's
    /// for `FIELD_KEPT` once the list misses it; hidden ones are left out. The order is the
    /// connected one, then the saved ones by signal, then the others by signal (then by label), cut
    /// to `NETWORKS_MAX`. Empty with the radio off.
    pub fn networks(&self) -> Vec<Network> {
        let Some(d) = self.device() else { return Vec::new() };
        if !self.enabled() {
            return Vec::new();
        }
        let connected = self.connected().map(|a| a.ssid.as_slice());
        let mut best: Vec<&AccessPoint> = Vec::new();
        // The access points read (`iter().flatten()` yields nothing when they were not read), then the
        // connected one, so that it is listed even when the list misses it.
        for ap in d.access_points.iter().flatten().chain(self.connected()) {
            if hidden(&ap.ssid) {
                continue;
            }
            match best.iter_mut().find(|b| b.ssid == ap.ssid) {
                Some(b) if ap.strength > b.strength => *b = ap,
                Some(_) => {}
                None => best.push(ap),
            }
        }
        if let Some(f) = &self.field
            && !best.iter().any(|b| b.ssid == f.ap.ssid)
        {
            best.push(&f.ap);
        }
        let saved = |ssid: &[u8]| d.saved.iter().flatten().find(|s| s.ssid == ssid).map(|s| s.uuid.clone());
        let mut v: Vec<Network> = best
            .into_iter()
            .map(|ap| Network {
                ssid: ap.ssid.clone(),
                label: label(&ap.ssid),
                strength: ap.strength,
                security: ap.security,
                saved: saved(&ap.ssid),
                connected: connected == Some(ap.ssid.as_slice()),
            })
            .collect();
        // Each network's sort key is a tuple, compared field by field: `false` sorts before `true`,
        // so the connected and then the saved come first; `Reverse` puts the strongest first.
        v.sort_by(|a, b| {
            (!a.connected, a.saved.is_none(), Reverse(a.strength), &a.label, &a.ssid).cmp(&(
                !b.connected,
                b.saved.is_none(),
                Reverse(b.strength),
                &b.label,
                &b.ssid,
            ))
        });
        v.truncate(NETWORKS_MAX);
        v
    }

    /// What Enter does on `n`: by its state first (connected, saved), then by whether nmcli can take
    /// its SSID, then by its security.
    pub fn kind(&self, n: &Network) -> Kind {
        let security = match n.security {
            Security::Open => WifiSecurity::Open,
            Security::Psk => WifiSecurity::Psk,
            Security::Enterprise | Security::Other => WifiSecurity::Other,
        };
        match enter_kind(&EnterView::new(n.connected, n.saved.is_some(), &n.ssid, security)) {
            EnterKind::Connected => Kind::Connected(self.device().and_then(|d| d.active_uuid.clone())),
            // The view said `saved` only for a `Some`: the `else` cannot happen.
            EnterKind::Saved => n.saved.clone().map_or(Kind::Unsupported, Kind::Saved),
            EnterKind::Open => Kind::Open,
            EnterKind::Secured => Kind::Secured,
            EnterKind::Unsupported => Kind::Unsupported,
        }
    }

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
        redraw |= session::expire(&mut self.failed, now);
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

    /// The open field's secret, for the wiring to hand to nmcli (`quick_spawn_secret` in `app.rs`).
    pub fn password(&self) -> Option<&Secret> {
        self.field.as_ref().map(|f| &f.secret)
    }

    /// The wiring handed the password over (or could not): the field closes, its buffer wiped.
    pub fn password_sent(&mut self) {
        self.close_field();
    }

    /// The field closes (dropped: its buffer wiped), the selection back on its network.
    fn close_field(&mut self) {
        if let Some(f) = self.field.take() {
            self.pick = Pick::Network(f.ap.ssid.clone());
        }
    }

    /// The attempt on `ssid` begins: the saved profiles noted, no `failed` mark.
    fn begin(&mut self, ssid: &[u8], creates: bool, now: Instant) {
        self.attempt = Some(Attempt::new(ssid, creates, self.state.as_ref(), now));
        self.failed = None;
    }

    /// The picks in order: the networks (the field under its own), then `More…` when shown.
    fn picks(&self, nets: &[Network], config: &QuickConfig) -> Vec<Pick> {
        let mut v = Vec::new();
        for n in nets {
            v.push(Pick::Network(n.ssid.clone()));
            if self.field.as_ref().is_some_and(|f| f.ap.ssid == n.ssid) {
                v.push(Pick::Password);
            }
        }
        if self.login {
            v.push(Pick::Login);
        }
        if crate::features::quick::more::wifi(config).shown() {
            v.push(Pick::More);
        }
        v
    }

    /// Before each use: with no device the detail closes; the selection goes back on a pick that
    /// exists (the first one when its own went; none while the list is being waited for).
    pub fn fit(&mut self, config: &QuickConfig, ask: PortalAsk) {
        (self.login, self.recheck) = (ask.login, ask.recheck);
        if !self.shows() {
            // The detail opened before the state: it waits for it, closing only on a state without a device.
            if !self.awaiting {
                self.close_detail();
            }
            return;
        }
        if !self.open {
            return;
        }
        let nets = self.networks();
        if self.field.as_ref().is_some_and(|f| !nets.iter().any(|n| n.ssid == f.ap.ssid)) {
            self.field = None;
        }
        // Searching (the list not read yet, no network known): the selection waits for the list,
        // never left on `More…` once it arrives.
        let searching = nets.is_empty() && self.enabled() && self.device().is_some_and(|d| d.access_points.is_none());
        let was_searching = self.searching;
        self.searching = searching;
        if was_searching
            && !searching
            && self.pick == Pick::More
            && let Some(first) = nets.first()
        {
            self.pick = Pick::Network(first.ssid.clone());
        }
        let picks = self.picks(&nets, config);
        if !picks.contains(&self.pick) {
            self.pick = if searching { Pick::None } else { picks.into_iter().next().unwrap_or_default() };
        }
    }

    /// The detail's lines: its header, a separator, the networks (or a note), and `More…` after a
    /// separator when configured.
    pub fn lines(&self, config: &QuickConfig) -> Vec<Line> {
        let mut v = vec![Line::WifiHeader, Line::Separator];
        if self.awaiting {
            v.push(Line::WifiNote(WAITING));
            return v;
        }
        let nets = self.networks();
        let listed = self.device().is_some_and(|d| d.access_points.is_some());
        if !self.enabled() {
            v.push(Line::WifiNote(OFF_NOTE));
        } else if nets.is_empty() {
            v.push(Line::WifiNote(if listed { NO_NETWORKS } else { SEARCHING }));
        } else {
            for (i, n) in nets.iter().enumerate() {
                v.push(Line::Network(i));
                if self.field.as_ref().is_some_and(|f| f.ap.ssid == n.ssid) {
                    v.push(Line::Password);
                }
            }
        }
        let more = crate::features::quick::more::wifi(config).shown();
        if self.login || more {
            v.push(Line::Separator);
        }
        if self.login {
            v.push(Line::PortalLogin);
        }
        if more {
            v.push(Line::WifiMore);
        }
        v
    }

    /// Whether `line` is the selected one (`nets` is `networks()`, which the caller already has).
    pub fn is_selected(&self, line: Line, nets: &[Network]) -> bool {
        match (line, &self.pick) {
            (Line::Network(i), Pick::Network(s)) => nets.get(i).is_some_and(|n| n.ssid == *s),
            (Line::PortalLogin, Pick::Login) | (Line::WifiMore, Pick::More) | (Line::Password, Pick::Password) => true,
            _ => false,
        }
    }

    /// Keys in the detail: ↑ ↓ Home End over the networks and `More…` (never wrapping), Enter acts,
    /// Escape or ← go back to the rows. The open field takes them first (`field_key`).
    pub fn key(&mut self, config: &QuickConfig, k: Key, now: Instant) -> QuickAction {
        if self.field.is_some() {
            return self.field_key(config, k, now);
        }
        let nets = self.networks();
        let picks = self.picks(&nets, config);
        let at = picks.iter().position(|p| *p == self.pick);
        match k {
            Key::Escape | Key::Left => {
                self.close_detail();
                return QuickAction::Redraw;
            }
            Key::Enter => return self.activate(config, &nets, now),
            Key::Char('s') => return self.share_picked(&nets),
            _ => {}
        }
        let Some(to) = nav(k, at, picks.len()) else { return QuickAction::Nothing };
        match picks.into_iter().nth(to) {
            Some(pick) => moved(&mut self.pick, pick),
            None => QuickAction::Nothing,
        }
    }

    /// Keys while the field is open: characters, Backspace, Ctrl+U edit; Enter sends; Escape closes
    /// the field (the detail stays); ↑ ↓ Home End close it and move.
    fn field_key(&mut self, config: &QuickConfig, k: Key, now: Instant) -> QuickAction {
        let Some(f) = self.field.as_mut() else { return QuickAction::Nothing };
        match k {
            Key::Char(c) => {
                if !f.secret.push(c) {
                    f.overflow = true;
                }
                QuickAction::Redraw
            }
            Key::Backspace => {
                if f.secret.pop() {
                    QuickAction::Redraw
                } else {
                    QuickAction::Nothing
                }
            }
            Key::CtrlU => {
                f.secret.wipe();
                f.overflow = false;
                QuickAction::Redraw
            }
            Key::Enter => self.send_password(now),
            Key::Escape => {
                self.close_field();
                QuickAction::Redraw
            }
            Key::Up | Key::Down | Key::CtrlP | Key::CtrlN | Key::Home | Key::End => {
                self.close_field();
                self.key(config, k, now)
            }
            _ => QuickAction::Nothing,
        }
    }

    /// Enter in the field: `nmcli --ask device wifi connect <ssid>`, the password for its standard
    /// input (`QuickAction::RunSecret`); refused empty, after an overflow, or while an attempt runs.
    fn send_password(&mut self, now: Instant) -> QuickAction {
        let Some(f) = &self.field else { return QuickAction::Nothing };
        if f.overflow || f.secret.is_empty() || self.attempt.is_some() {
            return QuickAction::Nothing;
        }
        let Ok(ssid) = std::str::from_utf8(&f.ap.ssid) else { return QuickAction::Nothing };
        let argv = wifi_enter_argv(WifiEnter::Secured { ssid });
        let target = f.ap.ssid.clone();
        self.begin(&target, true, now);
        QuickAction::RunSecret { argv, what: "wifi connect (password)".into() }
    }

    /// Enter on the selection: `More…` runs, a network is entered, the password row does nothing
    /// (Enter in the field is `field_key`'s).
    fn activate(&mut self, config: &QuickConfig, nets: &[Network], now: Instant) -> QuickAction {
        match self.pick.clone() {
            Pick::Login => QuickAction::PortalLogin,
            Pick::More => run_more(config),
            Pick::Network(ssid) => match nets.iter().find(|n| n.ssid == ssid) {
                Some(n) => self.enter(config, n, now),
                None => QuickAction::Nothing,
            },
            Pick::None | Pick::Password => QuickAction::Nothing,
        }
    }

    /// Enter on `n`: the exact nmcli command for its kind, the attempt it
    /// starts followed; the password field for a new secured one; `More…` chosen for one the panel
    /// does not handle. One attempt at a time: only `More…` goes on meanwhile.
    // one row per kind of network: each case reads on its own.
    #[allow(clippy::match_same_arms)]
    fn enter(&mut self, config: &QuickConfig, n: &Network, now: Instant) -> QuickAction {
        let kind = self.kind(n);
        if self.attempt.is_some() && kind != Kind::Unsupported {
            return QuickAction::Nothing;
        }
        match kind {
            Kind::Connected(Some(uuid)) => {
                QuickAction::Run { argv: wifi_enter_argv(WifiEnter::Disconnect { uuid: &uuid }), what: "wifi disconnect".into() }
            }
            Kind::Connected(None) => QuickAction::Nothing,
            Kind::Saved(uuid) => {
                self.begin(&n.ssid, false, now);
                QuickAction::Run { argv: wifi_enter_argv(WifiEnter::Saved { uuid: &uuid }), what: "wifi connect (saved)".into() }
            }
            Kind::Open => match std::str::from_utf8(&n.ssid) {
                Ok(ssid) => {
                    let action = QuickAction::Run { argv: wifi_enter_argv(WifiEnter::Open { ssid }), what: "wifi connect (open)".into() };
                    self.begin(&n.ssid, true, now);
                    action
                }
                Err(_) => QuickAction::Nothing,
            },
            Kind::Secured => {
                let ap = AccessPoint { ssid: n.ssid.clone(), strength: n.strength, security: n.security };
                self.field = Some(Field { ap, secret: Secret::new(), overflow: false, missing: None });
                self.pick = Pick::Password;
                QuickAction::Redraw
            }
            Kind::Unsupported if crate::features::quick::more::wifi(config).shown() => {
                self.pick = Pick::More;
                QuickAction::Redraw
            }
            Kind::Unsupported => QuickAction::Nothing,
        }
    }

    /// A press on a detail line (the left button only): a network is chosen and entered; `More…`
    /// runs; the header goes back. A press anywhere but the field closes it.
    pub fn press(&mut self, config: &QuickConfig, line: Line, x: u16, b: Button, now: Instant) -> QuickAction {
        if b != Button::Left {
            return QuickAction::Nothing;
        }
        if line != Line::Password {
            self.close_field();
        }
        match line {
            Line::WifiHeader => {
                self.close_detail();
                QuickAction::Redraw
            }
            Line::Network(i) => {
                let nets = self.networks();
                let Some(n) = nets.get(i) else { return QuickAction::Nothing };
                if tag_columns(crate::features::quick::WIDTH + 2).contains(&x)
                    && let Some(share) = self.share_shown(n)
                {
                    self.pick = Pick::Network(n.ssid.clone());
                    return share;
                }
                let before = self.pick.clone();
                self.pick = Pick::Network(n.ssid.clone());
                let a = self.enter(config, n, now);
                if a == QuickAction::Nothing && self.pick != before { QuickAction::Redraw } else { a }
            }
            Line::PortalLogin => {
                self.pick = Pick::Login;
                QuickAction::PortalLogin
            }
            Line::WifiMore => {
                self.pick = Pick::More;
                run_more(config)
            }
            _ => QuickAction::Nothing,
        }
    }

    /// Sharing `n` as a QR code: the program is there and `n` is the connection that is up, under a uuid
    /// the program would accept (`valid_uuid`: nothing else reaches its argument list).
    fn share_of(&self, n: &Network) -> Option<QuickAction> {
        let program = self.share.as_deref()?;
        let uuid = self.device()?.active_uuid.as_deref().filter(|u| n.connected && alpheus_common::backends::network::valid_uuid(u))?;
        Some(QuickAction::RunAndClose { argv: share_argv(program, uuid), what: "wifi share".into() })
    }

    /// `share_of`, only while the `share` tag is the one drawn: under a `…` or a `failed` the row
    /// is not a share button.
    fn share_shown(&self, n: &Network) -> Option<QuickAction> {
        if self.tag(n).0 == SHARE_TAG { self.share_of(n) } else { None }
    }

    /// `s` on the picked network: its QR code when it can be shared, else nothing.
    fn share_picked(&self, nets: &[Network]) -> QuickAction {
        let Pick::Network(ssid) = &self.pick else { return QuickAction::Nothing };
        nets.iter().find(|n| n.ssid == *ssid).and_then(|n| self.share_shown(n)).unwrap_or(QuickAction::Nothing)
    }

    /// The tag after a network's marks: `…` during its attempt, `failed` (warn) for `FAILED_SHOWN`
    /// after, `share` on the connected network when the QR program is there, else `saved` (dimmed) or nothing. See docs/decisions.md, "A row under connection reads
    /// `…`".
    fn tag(&self, n: &Network) -> (&'static str, Style) {
        if self.attempt.as_ref().is_some_and(|a| a.ssid == n.ssid) {
            (RUNNING_TAG, Style::MUTED)
        } else if self.failed.as_ref().is_some_and(|(s, _)| *s == n.ssid) {
            (FAILED_TAG, Style::WARN)
        } else if self.share_of(n).is_some() {
            (SHARE_TAG, Style::MUTED)
        } else if n.saved.is_some() {
            (SAVED_TAG, Style::MUTED)
        } else {
            ("", Style::NORMAL)
        }
    }

    /// One detail line into `g` (`WIDTH + 2` wide, a pad cell each side).
    pub fn draw(&self, g: &mut Grid, line: Line, nets: &[Network], selected: bool) {
        match line {
            Line::WifiHeader => text_row(g, None, "‹ Wi-Fi", "", Style::NORMAL, false),
            Line::WifiNote(note) => note_row(g, note),
            Line::PortalLogin => text_row(g, Some(' '), "Log in…", "", Style::NORMAL, selected),
            Line::WifiMore => text_row(g, Some(' '), "More…", "", Style::NORMAL, selected),
            Line::Network(i) => {
                if let Some(n) = nets.get(i) {
                    let (tag, style) = self.tag(n);
                    network_row(g, n, tag, style, selected);
                }
            }
            Line::Password => {
                if let Some(f) = &self.field {
                    password_row(g, f, selected);
                }
            }
            _ => {}
        }
    }
}
// The tests of the follower (glue, `quick/app/wifi_follow.rs`) still live in `tests.rs`.
#[cfg(test)]
use crate::features::quick::app::WifiFollow;
// The tests wait at their old place until the orchestrator moves them beside this file.
#[cfg(test)]
#[path = "../../wifi/tests.rs"]
mod tests;
