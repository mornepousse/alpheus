//! `SystemState`, what the domains say, as one session publishes it.

use crate::battery::limitable::Limitable;
use crate::nm::uplink::trusted::Trusted;
use alpheus_sources::network::uplink::Uplink;

use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_vocab::power::power_state::PowerState;

/// What the domains say. Per domain, None: "–" — its read failed, or it
/// isn't read (its module isn't shown, nothing draws it).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemState {
    pub network: Option<NetState>,
    pub bluetooth: Option<BtState>,
    pub battery: Option<PowerState>,
    pub power: Option<ProfileState>,
    /// The system manager's count of failed units (`units::read`); None: not read, nobody owns
    /// systemd1, or its read failed. When it was last read is not here: it would make every read
    /// differ and the bar redraw (`Msg::UnitsRead` says it).
    pub units: Option<u32>,
    /// UPower's owner and the batteries it can limit, as the last battery read left them (the
    /// keeper's input; never shown).
    pub charge: Option<Limitable>,
    /// The one-shot full charge is on (the keeper's, merged into the battery by `messages`).
    pub charge_one_shot: bool,
    /// The quick panel's Wi-Fi, only while it is open; None otherwise.
    pub wifi: Option<WifiState>,
    /// The open `wifi` was read for (`WifiTap::snapshot`): the panel drops a state read for an
    /// earlier open.
    pub wifi_open: u64,
    /// The quick panel's Bluetooth, only while it is open; None
    /// otherwise. The bar's `bluetooth` is separate and unchanged.
    pub bt: Option<BtView>,
    /// The open `bt` was read for (`BtTap::snapshot`), as `wifi_open`.
    pub bt_open: u64,
    /// The quick panel's VPN profiles and active VPN connections, only while it is open; None otherwise.
    pub vpn: Option<VpnState>,
    /// The open `vpn` was read for (`VpnTap::snapshot`), as `wifi_open`.
    pub vpn_open: u64,
    /// `[auto] shield`'s trusted SSIDs, what the session reads the uplink for; None: it is never
    /// read. An input of the reads, the same in every state of a session.
    pub trusted: Option<Trusted>,
    /// The Wi-Fi uplink and its trusted verdict, read with the network domain when `trusted` is set;
    /// None otherwise, or while the read fails. Never shown: it rides its own message (`Msg::Uplink`).
    pub uplink: Option<Uplink>,
}
