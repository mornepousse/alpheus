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
//! - panic (clippy denies `unwrap`, `expect` and `panic!`, see the crate's `lib.rs`);
//! - read a clock: the caller passes `now` (no guardrail checks it).
//!
//! See: docs/features/quick-settings.md, docs/decisions.md ("A Wi-Fi attempt on a new network
//! outlives the quick panel", "The Wi-Fi password lives in one boxed buffer that is wiped").

use crate::layout::draw::{note_row, text_row};
use crate::layout::line::Line;
use crate::panel::quick::{FAILED_TAG, RUNNING_TAG, run};
use crate::panel::quick_action::QuickAction;
use alpheus_bar::launch::session::LOCK;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::list;
use alpheus_base::text;
use alpheus_config::panels::quick_config::QuickConfig;
use alpheus_sources::network::wifi::access_point::AccessPoint;
use alpheus_sources::network::wifi::saved_wifi::SavedWifi;
use alpheus_sources::network::wifi::wifi_device::WifiDevice;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub mod attempt;
mod connect;
pub mod field;
pub mod kind;
mod listing;
pub mod network;
pub mod outcome;
pub mod pick;
pub(super) mod rows;
pub mod secret;
mod state;

use attempt::Attempt;
use field::Field;
use network::Network;
use outcome::Outcome;
use pick::Pick;

use rows::{hidden, label, steps};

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
/// Why an attempt ended with NetworkManager gone (the VPN list ends its attempt with the same
/// words, and the wiring's follower its own).
pub const NM_GONE: &str = "NetworkManager went away";
/// Why an attempt failed on a state kept through another domain's outage: its profile is kept. See
/// docs/decisions.md, "A failed Wi-Fi attempt deletes its new profile only when sure".
const STALE: &str = "no fresh state since an outage";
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
    /// The QR program, when it was found (set at the panel's open): the connected row
    /// then offers `share`.
    pub share: Option<PathBuf>,
}

/// Whether `what` (the short word an action carries for the log) is one of the actions that start
/// an attempt (`Wifi::enter` and `send_password` build them).
pub fn starts_attempt(what: &str) -> bool {
    what.starts_with("wifi connect")
}

/// `More…`: `wifi_more` as given, else the managed window on the network tool; then the panel
/// closes. Nothing when it is empty.
fn run_more(config: &QuickConfig) -> QuickAction {
    crate::panel::more::wifi(config).action("wifi more")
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

    /// The field closes (dropped: its buffer wiped), the selection back on its network.
    fn close_field(&mut self) {
        if let Some(f) = self.field.take() {
            self.pick = Pick::Network(f.ap.ssid);
        }
    }

    /// The attempt on `ssid` begins: the saved profiles noted, no `failed` mark.
    pub(super) fn begin(&mut self, ssid: &[u8], creates: bool, now: Instant) {
        self.attempt = Some(Attempt::new(ssid, creates, self.state.as_ref(), now));
        self.failed = None;
    }
}
