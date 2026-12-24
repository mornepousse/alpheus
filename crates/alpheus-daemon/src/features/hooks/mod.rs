//! The event hooks' pure half: which events exist, when each one fires, and what it hands to the hook.
//!
//! Never:
//! - read a clock: the caller passes `now`, so a test can pick any instant;
//! - read a file, or start anything (a thread, a process, a timer);
//! - hand a hook anything but the variables of `Event::env`: event data is never an argument, and
//!   a device or profile name is cleaned and cut first (`clean_value`);
//! - panic: no unwrap, expect or panic macro in its production code (a guardrail checks).
//!
//! See: docs/features/hooks.md and
//! docs/decisions.md ("A hook fires on a change, never for the state at start", "A hook's data
//! reaches it through the environment, never the arguments", "Each hook has a token bucket",
//! "A source that is down is not a state").

use alpheus_bar::state::failed::Failed;
use alpheus_bar::state::msg::Msg;
use alpheus_common::theme::mode::Mode;
use alpheus_config::commands::hooks_config::HooksConfig;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::link::Link;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::power::profile::Profile;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::power_state::PowerState;
use alpheus_vocab::privacy::capture::Capture;
use std::time::{Duration, Instant};

mod bt_change;
mod capture_kind;
mod event;
mod fire;
mod hook_id;
mod vars;
mod verdict;

use bt_change::BtChange;
use capture_kind::CaptureKind;
pub use event::Event;
pub use fire::Fire;
pub use hook_id::HookId;
use vars::unset_for;
pub use verdict::Verdict;

/// How many events there are: the length of `HookId::ALL`.
pub const COUNT: usize = 13;
/// After start, a change only moves its seed, so that the state at start never fires a hook: the
/// portal's first answer, the first graph, a profile applied at start. `HookId::Started` alone
/// ignores it. See docs/decisions.md, "A hook fires on a change, never for the state at start".
pub const QUIET: Duration = Duration::from_secs(3);
/// A hook may run this many times in a burst, then once per `REFILL`. See docs/decisions.md, "Each
/// hook has a token bucket".
pub const BURST: u32 = 5;
/// The time it takes the bucket of one event to give back one run.
pub const REFILL: Duration = Duration::from_secs(3);

/// The token bucket of one event.
#[derive(Debug, Clone, Copy)]
struct Bucket {
    /// Runs left: at most `BURST`.
    tokens: u32,
    /// The instant the tokens were last counted; a token comes back each `REFILL` after it.
    at: Instant,
    /// The drop of this episode was already said (until the next run).
    throttled: bool,
}

/// The hooks' state: the commands, the seeds of every event, the quiet window and the buckets.
pub struct Hooks {
    /// The configured argv of each event, in the order of `HookId::ALL`; empty: no hook.
    commands: [Vec<String>; COUNT],
    quiet_until: Instant,
    buckets: [Bucket; COUNT],
    // The seeds of the `Option` fields below: the last value seen of each event. None until the
    // first one arrives, which is then a seed and never a change.
    network: Option<Option<Link>>,
    vpn: Option<bool>,
    /// Powered, the connected devices' names sorted.
    bluetooth: Option<(bool, Vec<String>)>,
    charge: Option<Charge>,
    percent: Option<u8>,
    profile: Option<Profile>,
    mode: Option<Mode>,
    /// The indicators last seen, in the order microphone, camera, screen.
    capture: [bool; 3],
    /// The sound source and the compositor are down: their part of the capture is no state.
    sound_down: bool,
    compositor_down: bool,
    /// `quiet_over` already said so.
    quiet_said: bool,
    /// The last count of each manager that was known, and the total last seen.
    failed: Failed,
    failed_total: Option<u32>,
}

/// Keeps `new` as the event's seed, and says whether it is a change: true only when a seed was
/// already there and differs from `new`. The first value (no seed yet) is never a change.
///
/// It stores the seed whatever it answers, so callers put it last in an `&&`: the seed then moves
/// only when the checks before it pass.
///
/// (The `<T: Copy + PartialEq>` after the name says: any type that can be copied and compared.)
/// It is generic because six events (network, VPN, battery charge, battery level, power profile and
/// theme mode) keep a seed of six different types and need this one comparison rule, instead of six
/// copies of it.
fn changed<T: Copy + PartialEq>(seed: &mut Option<T>, new: T) -> bool {
    match seed.replace(new) {
        Some(old) => old != new,
        None => false,
    }
}

impl Hooks {
    /// None when no hook is set: the daemon then keeps nothing of this module.
    pub fn new(cfg: &HooksConfig, now: Instant) -> Option<Hooks> {
        if cfg.is_empty() {
            return None;
        }
        // `cfg.commands()` lists the commands in the order of `HookId::ALL`.
        let mut commands: [Vec<String>; COUNT] = Default::default();
        for (slot, (_, command)) in commands.iter_mut().zip(cfg.commands()) {
            *slot = command.to_vec();
        }
        Some(Hooks {
            commands,
            quiet_until: now + QUIET,
            buckets: [Bucket { tokens: BURST, at: now, throttled: false }; COUNT],
            network: None,
            vpn: None,
            bluetooth: None,
            charge: None,
            percent: None,
            profile: None,
            mode: None,
            capture: [false; 3],
            sound_down: false,
            compositor_down: false,
            quiet_said: false,
            failed: Failed::default(),
            failed_total: None,
        })
    }

    /// Whether a hook is set for `id`.
    pub fn wants(&self, id: HookId) -> bool {
        match self.commands.get(id.index()) {
            Some(command) => !command.is_empty(),
            None => false,
        }
    }

    /// How many hooks are configured.
    pub fn set(&self) -> usize {
        self.commands.iter().filter(|c| !c.is_empty()).count()
    }

    /// The edges a source's message makes, in the order they happened; the first value is a seed.
    /// A source going down, absent or unreadable is not a state: nothing, the seed stays.
    pub fn on_msg(&mut self, m: &Msg) -> Vec<Event> {
        let mut out = Vec::new();
        match m {
            Msg::Sound(s) => self.sound_down = s.is_none(),
            Msg::Compositor(c) => self.compositor_down = c.is_none(),
            Msg::Network(Some(state)) => self.network_edges(state, &mut out),
            Msg::Bluetooth(Some(state)) if self.wants(HookId::Bluetooth) => self.bluetooth_edges(state, &mut out),
            Msg::Battery(Some(PowerState { laptop: Some(b), .. })) => {
                // An unknown charge is no state: it neither fires nor moves the seed.
                if self.wants(HookId::BatteryCharge) && b.charge != Charge::Unknown && changed(&mut self.charge, b.charge) {
                    out.push(Event::BatteryCharge(*b));
                }
                // The charge comes before the level when one reading changes both.
                if self.wants(HookId::BatteryLevel) && changed(&mut self.percent, b.percent) {
                    out.push(Event::BatteryLevel(*b));
                }
            }
            // A count that is down (None) is no state: the last known one stays.
            Msg::Units(Some(n)) if self.wants(HookId::FailedUnits) => {
                let first = self.failed.system.replace(*n).is_none();
                out.extend(self.failed_edge(first));
            }
            Msg::UserUnits(Some(n)) if self.wants(HookId::FailedUnits) => {
                let first = self.failed.user.replace(*n).is_none();
                out.extend(self.failed_edge(first));
            }
            // The condition after `if` (a guard) also stores the seed, but only when the hook is set.
            Msg::Profile(Some(ProfileState { active: Some(p), .. }))
                if self.wants(HookId::PowerProfile) && changed(&mut self.profile, *p) =>
            {
                out.push(Event::PowerProfile(*p));
            }
            _ => {}
        }
        out
    }

    /// The edges of a network message: the kind of the primary connection, then the VPN.
    fn network_edges(&mut self, state: &NetState, out: &mut Vec<Event>) {
        // The kind of the primary connection (None: offline), and whether a VPN is on.
        let (link, vpn) = match state {
            NetState::Absent => return,
            NetState::Offline => (None, false),
            NetState::Online { link, vpns, .. } => (Some(*link), *vpns > 0),
        };
        if self.wants(HookId::Network) && changed(&mut self.network, link) {
            out.push(Event::Network(link));
        }
        if self.wants(HookId::Vpn) && changed(&mut self.vpn, vpn) {
            out.push(Event::Vpn(vpn));
        }
    }

    /// The edges of a Bluetooth message: the adapter, and the connected devices' names.
    fn bluetooth_edges(&mut self, state: &BtState, out: &mut Vec<Event>) {
        // Whether the adapter is powered, and the connected devices' names, sorted.
        let now = match state {
            BtState::Absent => return,
            BtState::Off => (false, Vec::new()),
            BtState::On { devices } => {
                let mut names: Vec<String> = devices.iter().map(|d| d.name.clone()).collect();
                names.sort();
                (true, names)
            }
        };
        if let Some((was_on, was)) = self.bluetooth.replace(now.clone()) {
            let (is_on, names) = now;
            // The adapter powering on comes before its devices connecting.
            if is_on && !was_on {
                out.push(Event::Bluetooth(BtChange::On));
            }
            // A multiset difference: two devices named alike count twice. A device that was
            // connected and no longer is has disconnected; what is left of `added`
            // after every old device was looked for is the devices that connected.
            let mut added = names;
            for old in was {
                match added.iter().position(|n| *n == old) {
                    Some(i) => {
                        added.remove(i);
                    }
                    None => out.push(Event::Bluetooth(BtChange::Disconnected(old))),
                }
            }
            out.extend(added.into_iter().map(|n| Event::Bluetooth(BtChange::Connected(n))));
            // The adapter powering off comes after its devices disconnecting.
            if !is_on && was_on {
                out.push(Event::Bluetooth(BtChange::Off));
            }
        }
    }

    /// The total of the known counts against the last one seen. A manager's first answer (`seed`),
    /// whenever it arrives, only moves the seed: it is no change, just one more count known.
    fn failed_edge(&mut self, seed: bool) -> Option<Event> {
        // `?` after a value that may be None ends the function with None: no count known yet.
        let total = alpheus_bar::state::failed::failed_total(&self.failed)?;
        let old = self.failed_total.replace(total);
        if seed {
            return None;
        }
        match old {
            Some(old) if old != total => Some(Event::FailedUnits { total, system: self.failed.system, user: self.failed.user }),
            _ => None,
        }
    }

    /// The mode in effect: a seed, then an edge on each change. `settled`: the mode is the user's
    /// choice or the portal has answered; before that, `auto` holds a fallback that is no state.
    pub fn on_mode(&mut self, mode: Mode, settled: bool) -> Option<Event> {
        if !settled || !self.wants(HookId::ThemeMode) {
            return None;
        }
        if changed(&mut self.mode, mode) { Some(Event::ThemeMode(mode)) } else { None }
    }

    /// The indicators against the last ones (all off at start), microphone, camera, screen. While
    /// the sound source is down the microphone, the camera and the screen are kept, while the
    /// compositor is down the screen: a source down is not a state (docs/decisions.md,
    /// "A source that is down is not a state"), and they are compared again once it is back.
    pub fn on_capture(&mut self, c: &Capture) -> Vec<Event> {
        if !self.wants(HookId::Privacy) {
            return Vec::new();
        }
        let now = [c.mic.active(), c.camera.active(), c.screen.active()];
        let kinds = [CaptureKind::Microphone, CaptureKind::Camera, CaptureKind::Screen];
        let mut out = Vec::new();
        // Which indicators keep their last value because their source is down.
        let kept = [self.sound_down, self.sound_down, self.sound_down || self.compositor_down];
        let mut next = self.capture;
        for (i, kind) in kinds.into_iter().enumerate() {
            if kept[i] {
                continue;
            }
            if next[i] != now[i] {
                out.push(Event::Privacy(kind, now[i]));
            }
            next[i] = now[i];
        }
        self.capture = next;
        out
    }

    /// True once, at the first call from `QUIET` after start on: the log's marker that the changes
    /// after it count (the headless tests tell a change inside the window from one past it).
    pub fn quiet_over(&mut self, now: Instant) -> bool {
        if now < self.quiet_until || self.quiet_said {
            return false;
        }
        self.quiet_said = true;
        true
    }

    /// Whether `e` runs now: its hook set, past the quiet window (`Started` apart), a token left.
    pub fn fire(&mut self, e: Event, now: Instant) -> Verdict {
        let id = e.id();
        if !self.wants(id) || (id != HookId::Started && now < self.quiet_until) {
            return Verdict::Dropped;
        }
        let Some(bucket) = self.buckets.get_mut(id.index()) else { return Verdict::Dropped };
        // Give back the tokens earned since `bucket.at`: one per whole `REFILL`, never past `BURST`
        // (the `min` also keeps the count small enough to convert to `u32`).
        if bucket.tokens < BURST {
            let whole = (now.saturating_duration_since(bucket.at).as_nanos() / REFILL.as_nanos()).min(u128::from(BURST)) as u32;
            bucket.tokens = (bucket.tokens + whole).min(BURST);
            bucket.at += REFILL * whole;
        }
        // A full bucket counts from now.
        if bucket.tokens == BURST {
            bucket.at = now;
        }
        if bucket.tokens == 0 {
            // The first drop of an episode is said once; the next ones are dropped in silence.
            if bucket.throttled {
                return Verdict::Dropped;
            }
            bucket.throttled = true;
            return Verdict::Throttled(id);
        }
        bucket.tokens -= 1;
        bucket.throttled = false;
        let argv = self.commands.get(id.index()).cloned().unwrap_or_default();
        let env = e.env();
        let unset = unset_for(&env);
        Verdict::Run(Fire { id, argv, env, unset })
    }
}

pub mod app;

#[cfg(test)]
mod tests;
