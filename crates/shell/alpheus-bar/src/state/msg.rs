//! `Msg`, what a source can say to the bar.

use crate::state::custom::CustomSlot;
use alpheus_base::sys::clock::LocalTime;
use alpheus_compositor::state::compositor_state::CompositorState;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_sources::resources::sample::Sample;
use alpheus_sources::session::tray::tray_icon::TrayIcon;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::media::media_view::MediaView;
use alpheus_vocab::notify::notify_view::NotifyView;
use alpheus_vocab::power::power_state::PowerState;
use alpheus_vocab::timer::timer_chip::TimerChip;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// None: the compositor source is down.
    Compositor(Option<CompositorState>),
    Clock(LocalTime),
    /// None: that source is down ("–").
    Sound(Option<SoundState>),
    Network(Option<NetState>),
    Bluetooth(Option<BtState>),
    Battery(Option<PowerState>),
    /// power-profiles-daemon; None: the system bus is down.
    Profile(Option<ProfileState>),
    /// The quick panel's Wi-Fi, only while the panel is open: moved into it
    /// (`quick_take`), never kept by the bar. `state` None: the panel closed, or the system bus is
    /// down. `open`: the panel's open it was read for (`WifiTap::snapshot`); None, the bus down: any.
    Wifi {
        open: Option<u64>,
        state: Option<WifiState>,
    },
    /// The quick panel's Bluetooth, only while it is open: the panel's
    /// (`quick/app/mod.rs` takes it), never kept by the bar. `state` None: the panel closed, BlueZ
    /// gone or the system bus down. `open`: as `Wifi`'s (`BtTap::snapshot`).
    Bt {
        open: Option<u64>,
        state: Option<BtView>,
    },
    /// The quick panel's VPN profiles and active VPN connections, only while
    /// it is open: the panel's, never kept by the bar. `state` None: the panel closed or the system
    /// bus down. `open`: as `Wifi`'s (`VpnTap::snapshot`).
    Vpn {
        open: Option<u64>,
        state: Option<VpnState>,
    },
    /// systemd's count of failed units on the system bus; None: not read,
    /// nobody owns systemd1, its read failed, or the system bus is down.
    Units(Option<u32>),
    /// The Wi-Fi uplink, only with `[auto] shield` (`sources::dbus::uplink`): read by the automatic
    /// behaviours before the bar keeps anything, never drawn.
    Uplink(alpheus_sources::network::uplink::Uplink),
    /// The failed-units count was just read, whatever it said (sent outside the published state: a
    /// second read of the same count changes nothing the bar draws). No redraw: it asks the user
    /// manager's count again (the user's own link, `failed/app/mod.rs`).
    UnitsRead,
    /// The user manager's count of failed units, from the session bus (the system's is `Units`);
    /// None: not read, no user manager, or the session bus is down.
    UserUnits(Option<u32>),
    Resources(Sample),
    /// The tray's shown items, rebuilt whole by the wiring.
    Tray(Vec<TrayIcon>),
    /// What the media module shows; None: no player, or every player stopped.
    Media(Option<MediaView>),
    /// What the bell shows: the unread count, do-not-disturb, whether the
    /// name is ours. Sent by the wiring from the first word of the server on.
    Notifications(NotifyView),
    /// What the timer's chip shows; None: hidden.
    Timer(Option<TimerChip>),
    /// The active push-driven custom slots, in the order `bar.toml` declares them; empty: hidden.
    Custom(Vec<CustomSlot>),
}
