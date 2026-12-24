//! `Event`, one change a hook may run for, and the variables it hands to the hook.

use crate::features::hooks::bt_change::BtChange;
use crate::features::hooks::capture_kind::CaptureKind;
use crate::features::hooks::hook_id::HookId;
use crate::features::hooks::vars::{address_like, clean_value};
use alpheus_common::theme::mode::Mode;
use alpheus_sources::network::link::Link;
use alpheus_sources::power::profile::Profile;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;

/// One change that may fire a hook, with the data its variables are made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Started,
    ThemeMode(Mode),
    Dnd(bool),
    BatteryCharge(Battery),
    BatteryLevel(Battery),
    PowerProfile(Profile),
    /// The primary connection's kind; None: offline.
    Network(Option<Link>),
    Vpn(bool),
    Bluetooth(BtChange),
    Privacy(CaptureKind, bool),
    /// The applied profile's name.
    Displays(String),
    /// Shield mode turned on (true) or off.
    Shield(bool),
    /// The failed units' total changed; each manager's count when known.
    FailedUnits {
        total: u32,
        system: Option<u32>,
        user: Option<u32>,
    },
}

/// The word a hook reads for a switch.
fn on_off(on: bool) -> String {
    if on { "on".to_string() } else { "off".to_string() }
}

/// The word a hook reads for a charge state.
fn charge_word(c: Charge) -> &'static str {
    match c {
        Charge::Charging => "charging",
        Charge::Discharging => "discharging",
        Charge::Full => "full",
        Charge::PendingCharge => "pending",
        Charge::Unknown => "unknown",
    }
}

impl Event {
    /// Which hook this event runs.
    pub fn id(&self) -> HookId {
        match self {
            Event::Started => HookId::Started,
            Event::ThemeMode(_) => HookId::ThemeMode,
            Event::Dnd(_) => HookId::Dnd,
            Event::BatteryCharge(_) => HookId::BatteryCharge,
            Event::BatteryLevel(_) => HookId::BatteryLevel,
            Event::PowerProfile(_) => HookId::PowerProfile,
            Event::Network(_) => HookId::Network,
            Event::Vpn(_) => HookId::Vpn,
            Event::Bluetooth(_) => HookId::Bluetooth,
            Event::Privacy(..) => HookId::Privacy,
            Event::Displays(_) => HookId::Displays,
            Event::Shield(_) => HookId::Shield,
            Event::FailedUnits { .. } => HookId::FailedUnits,
        }
    }

    /// The variables the hook is given: `ALPHEUS_EVENT` first, then the event's own (the order of
    /// the variables table in docs/features/hooks.md).
    pub fn env(&self) -> Vec<(&'static str, String)> {
        let mut env = vec![("ALPHEUS_EVENT", self.id().key().to_string())];
        match self {
            Event::Started => {}
            Event::ThemeMode(m) => {
                let word = if *m == Mode::Dark { "dark" } else { "light" };
                env.push(("ALPHEUS_MODE", word.into()));
            }
            Event::Dnd(b) => env.push(("ALPHEUS_DND", on_off(*b))),
            Event::BatteryCharge(b) | Event::BatteryLevel(b) => {
                env.push(("ALPHEUS_CHARGE", charge_word(b.charge).into()));
                env.push(("ALPHEUS_PERCENT", b.percent.to_string()));
            }
            Event::PowerProfile(p) => env.push(("ALPHEUS_POWER_PROFILE", p.name().into())),
            Event::Network(link) => {
                let online = if link.is_some() { "online" } else { "offline" };
                env.push(("ALPHEUS_NETWORK", online.into()));
                let word = match link {
                    Some(Link::Wifi) => "wifi",
                    Some(Link::Ethernet) => "ethernet",
                    Some(Link::Vpn) => "vpn",
                    Some(Link::Other) => "other",
                    None => "none",
                };
                env.push(("ALPHEUS_LINK", word.into()));
            }
            Event::Vpn(b) => env.push(("ALPHEUS_VPN", on_off(*b))),
            Event::Bluetooth(change) => {
                // The device's name goes with a connection or a disconnection only.
                let (word, device) = match change {
                    BtChange::On => ("on", None),
                    BtChange::Off => ("off", None),
                    BtChange::Connected(n) => ("connected", Some(n)),
                    BtChange::Disconnected(n) => ("disconnected", Some(n)),
                };
                env.push(("ALPHEUS_BLUETOOTH", word.into()));
                if let Some(name) = device
                    && !address_like(name)
                {
                    env.push(("ALPHEUS_DEVICE", clean_value(name)));
                }
            }
            Event::Privacy(kind, b) => {
                let word = match kind {
                    CaptureKind::Microphone => "microphone",
                    CaptureKind::Camera => "camera",
                    CaptureKind::Screen => "screen",
                };
                env.push(("ALPHEUS_CAPTURE", word.into()));
                env.push(("ALPHEUS_STATE", on_off(*b)));
            }
            Event::Displays(name) => env.push(("ALPHEUS_DISPLAY_PROFILE", clean_value(name))),
            Event::Shield(b) => env.push(("ALPHEUS_SHIELD", on_off(*b))),
            Event::FailedUnits { total, system, user } => {
                env.push(("ALPHEUS_FAILED", total.to_string()));
                // A manager's count is given only once that manager has answered.
                if let Some(n) = system {
                    env.push(("ALPHEUS_FAILED_SYSTEM", n.to_string()));
                }
                if let Some(n) = user {
                    env.push(("ALPHEUS_FAILED_USER", n.to_string()));
                }
            }
        }
        env
    }
}
