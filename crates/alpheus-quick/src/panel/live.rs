//! `Live`, what the panel reads from the rest of the daemon, borrowed at each use.
//!
//! Never: read a clock, run a command, or panic.
//! See: docs/features/quick-settings.md

use crate::panel::dnd_read::DndRead;
use alpheus_bar::state::bar::Bar;
use alpheus_bar::state::feed::Feed;
use alpheus_base::sys::clock::LocalTime;
use alpheus_config::modules::network_config::NetworkConfig;
use alpheus_config::{bar::module_id::ModuleId, panels::quick_config::QuickConfig};
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::portal_ask::PortalAsk;
use alpheus_sources::network::reach::Reach;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::power::power_state::PowerState;
use alpheus_vocab::quick::night_row::NightRow;
pub use alpheus_vocab::shield::shield_view::ShieldView;

/// What the panel reads from the rest of the daemon, borrowed at each use (`live`).
#[derive(Debug, Clone, Copy)]
pub struct Live<'a> {
    /// pw-dump's state; None while it starts or is down (no volume, no microphone).
    pub sound: Option<&'a SoundState>,
    /// Do-not-disturb; None without the notifications module (no row).
    pub dnd: Option<bool>,
    /// The local `(hour, minute)` a timed do-not-disturb ends at; None when untimed or off.
    pub dnd_end: Option<(u8, u8)>,
    /// power-profiles-daemon's state; None while the system bus is down.
    pub profile: Option<&'a ProfileState>,
    pub config: &'a QuickConfig,
    /// `[power] builtins`: false hides the session row's four buttons, as it hides the menu's rows.
    pub session_builtins: bool,
    /// `[power] countdown`: the seconds Reboot and Power off count after their confirming press; 0: they run at once.
    pub session_countdown: u8,
    /// The bar's Bluetooth state; None while it is not read (no row).
    pub bluetooth: Option<&'a BtState>,
    /// Shield mode's view; None without `[shield]` (no row).
    pub shield: Option<ShieldView>,
    /// The bar's battery state; None while it is not read (no Battery row).
    pub battery: Option<&'a PowerState>,
    /// `[battery] charge_limit`: the Battery detail's button needs `Some(true)`.
    pub charge_limit: Option<bool>,
    /// `[auto] night_light`'s row text; None without the gamma global (the row is then the command's, or absent).
    pub night: Option<NightRow>,
    /// What the network's portal state asks of the Wi-Fi detail (`Log in…`, the connectivity check).
    pub portal: PortalAsk,
}

impl<'a> Live<'a> {
    /// Nothing read yet: no row but the ones `config` alone shows. A test names the parts it needs.
    pub fn bare(config: &'a QuickConfig) -> Live<'a> {
        Live {
            sound: None,
            dnd: None,
            dnd_end: None,
            profile: None,
            config,
            bluetooth: None,
            shield: None,
            battery: None,
            charge_limit: None,
            night: None,
            session_builtins: true,
            session_countdown: 0,
            portal: PortalAsk::default(),
        }
    }
}

/// The bar's state as the panel reads it.
pub fn live<'a>(bar: &'a Bar, dnd: DndRead) -> Live<'a> {
    live_with(bar, dnd, None)
}

/// `live`, with the native night light's row (`AutoApp::night_row`), which only the app can give.
pub fn live_with<'a>(bar: &'a Bar, dnd: DndRead, night: Option<NightRow>) -> Live<'a> {
    // Do-not-disturb has a row only when the notifications module runs: without it there is no
    // server to mute. See docs/decisions.md, "Do not disturb shows in the quick panel only with the
    // notifications module".
    let dnd_shown = if bar.config.modules.contains(&ModuleId::Notifications) { Some(dnd.on()) } else { None };
    Live {
        sound: match &bar.sound {
            Feed::Ready(s) => Some(s),
            _ => None,
        },
        dnd: dnd_shown,
        // A capture's do-not-disturb ends with the capture, not at a time, so it shows no `until`.
        dnd_end: match dnd.until() {
            Some(until) if dnd.on() && !dnd.by_sharing() => {
                let t = LocalTime::from_epoch(until as i64);
                Some((t.hour, t.minute))
            }
            _ => None,
        },
        profile: match &bar.profile {
            Feed::Ready(p) => Some(p),
            _ => None,
        },
        config: &bar.config.quick,
        session_builtins: bar.config.power.builtins,
        session_countdown: bar.config.power.countdown,
        bluetooth: match &bar.bluetooth {
            Feed::Ready(s) => Some(s),
            _ => None,
        },
        shield: bar.shield,
        battery: match &bar.battery {
            Feed::Ready(p) => Some(p),
            _ => None,
        },
        charge_limit: bar.config.battery.charge_limit,
        night,
        portal: ask_of(&bar.network, &bar.config.network),
    }
}

/// What the network's state asks of the Wi-Fi detail, read by `live_with`.
fn ask_of(net: &Feed<NetState>, config: &NetworkConfig) -> PortalAsk {
    let reach = match net {
        Feed::Ready(NetState::Online { reach, .. }) => Some(reach),
        _ => None,
    };
    let portal = matches!(reach, Some(Reach::Portal { .. }));
    PortalAsk { login: portal && !config.portal.is_empty(), recheck: portal || matches!(reach, Some(Reach::Limited)) }
}
