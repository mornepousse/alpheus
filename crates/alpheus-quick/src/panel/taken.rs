//! What the open quick panel takes from the bar's messages, and its own view of them.
//!
//! They are the sinks and headset at the open, and the Wi-Fi, Bluetooth and VPN states.
//!
//! Never: keep a Wi-Fi, Bluetooth or VPN state in the bar, put a device or profile name in a log
//!   line, or panic.
//! See: docs/features/quick-settings.md

use crate::panel::live::Live;
use crate::panel::quick::Quick;
use crate::panel::quick::follow::WifiNews;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::state::{bar::Bar, msg::Msg};
use alpheus_sources::bluetooth::bt_scope::BtScope;
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_sources::sound::headset::Headset;
use alpheus_sources::sound::sink::Sink;
use alpheus_sources::sound::sound_state::SoundState;
use std::time::Instant;

/// What `SoundTap::open` read when the panel opens: its sink list,
/// returned for the panel, and the rest given to the bar, so a microphone mute the base scope never
/// published (no `osd` module) shows at once. An empty model (pw-dump starting, or down since the
/// stream ended) leaves the bar as it is: no level-less row, never a dead PipeWire's volumes. True
/// when the bar's own drawing changed.
pub fn opened_sound(bar: &mut Bar, mut s: SoundState) -> (Vec<Sink>, Option<Headset>, bool) {
    let sinks = s.sinks.take().unwrap_or_default();
    let headset = s.headset.take();
    if s.sink.is_none() && s.source.is_none() {
        return (sinks, headset, false);
    }
    let redraw = bar.apply(Msg::Sound(Some(s)));
    (sinks, headset, redraw)
}

/// The sink list a bar message carries for the open panel, taken out of it (the bar never keeps
/// one): a sound message's own; none at all when pw-dump went (`Msg::Sound(None)`), so the outputs
/// detail closes and no `set-default` goes to a node id that is gone or recycled.
pub fn taken_sinks(m: &mut Msg) -> Option<Vec<Sink>> {
    match m {
        Msg::Sound(Some(s)) => s.sinks.take(),
        Msg::Sound(None) => Some(Vec::new()),
        _ => None,
    }
}

/// The headset a bar message carries for the open panel, taken out of it
/// like the sink list (the bar never keeps one), and read before `taken_sinks`: a message carries
/// the panel's state only when it has a sink list (`Scope::Panel`); a base-scope one, whose headset
/// is None for "not carried", gives None and leaves the panel's row alone. pw-dump gone
/// (`Msg::Sound(None)`) gives `Some(None)`, so the row goes; None: nothing to set.
pub fn taken_headset(m: &mut Msg) -> Option<Option<Headset>> {
    match m {
        Msg::Sound(Some(s)) => {
            let h = s.headset.take();
            if s.sinks.is_some() { Some(h) } else { None }
        }
        Msg::Sound(None) => Some(None),
        _ => None,
    }
}

/// The Wi-Fi state a bar message carries for the open panel, taken out of it
/// with the open it was read for: the bar never keeps one. None: not a Wi-Fi message.
pub fn taken_wifi(m: &mut Msg) -> Option<(Option<u64>, Option<WifiState>)> {
    match m {
        Msg::Wifi { open, state } => Some((*open, state.take())),
        _ => None,
    }
}

/// The VPN state a bar message carries for the open panel, taken out of it
/// with the open it was read for: the bar never keeps one. None: not a VPN message.
pub fn taken_vpn(m: &mut Msg) -> Option<(Option<u64>, Option<VpnState>)> {
    match m {
        Msg::Vpn { open, state } => Some((*open, state.take())),
        _ => None,
    }
}

/// A panel state read for `open` belongs to the tap's current open (`current`, from
/// `Tap::snapshot`); one read for an earlier open (a close's last word, a re-read under the
/// scope before) does not. Untagged (the system bus down), or with no tap: it
/// does.
pub fn open_current(open: Option<u64>, current: Option<u64>) -> bool {
    match (open, current) {
        (Some(open), Some(current)) => open == current,
        _ => true,
    }
}

/// The open panel's part of a Wi-Fi message: `Quick::follow_wifi` on a state of this open, nothing
/// for an earlier open's (`open_current`).
pub fn panel_wifi(
    q: &mut Quick,
    live: &Live,
    open: Option<u64>,
    state: Option<WifiState>,
    current: Option<u64>,
    now: Instant,
) -> Option<WifiNews> {
    if !open_current(open, current) {
        return None;
    }
    Some(q.follow_wifi(live, state, now))
}

/// The open panel's part of a VPN message: `Quick::follow_vpn` on a state of this open
/// (`open_current`), nothing for an earlier open's.
pub fn panel_vpn(
    q: &mut Quick,
    live: &Live,
    open: Option<u64>,
    state: Option<VpnState>,
    current: Option<u64>,
    now: Instant,
) -> Option<WifiNews> {
    if !open_current(open, current) {
        return None;
    }
    Some(q.follow_vpn(live, state, now))
}

/// The Bluetooth view a bar message carries for the open panel, taken out
/// of it with the open it was read for: the bar never keeps one. None: not a Bluetooth view message.
pub fn taken_bt(m: &mut Msg) -> Option<(Option<u64>, Option<BtView>)> {
    match m {
        Msg::Bt { open, state } => Some((*open, state.take())),
        _ => None,
    }
}

/// The open panel's part of a Bluetooth view message: `Quick::follow_bt` on a view of this open
/// (`open_current`, the same tags), nothing for an earlier open's.
pub fn panel_bt(
    q: &mut Quick,
    live: &Live,
    open: Option<u64>,
    view: Option<BtView>,
    current: Option<u64>,
    now: Instant,
) -> Option<QuickAction> {
    if !open_current(open, current) {
        return None;
    }
    Some(q.follow_bt(live, view, now))
}

/// A view of this open says BlueZ is no longer there to be reached: none (the bus
/// down, the Bluetooth domain out), or one with no adapter (BlueZ gone: the D-Bus thread reads
/// `BtState::Absent` between two owners). The acting connection is then let go.
pub fn bluez_left(open: Option<u64>, view: Option<&BtView>, current: Option<u64>) -> bool {
    if !open_current(open, current) {
        return false;
    }
    match view {
        Some(v) => v.adapter.is_none(),
        None => true,
    }
}

/// What the D-Bus thread reads of Bluetooth: nothing without a panel, else what its row and
/// detail show (`row_shown`: `Bt::shows` on the bar's state).
pub fn bt_scope_for(panel: Option<&Quick>, row_shown: bool) -> BtScope {
    match panel {
        Some(q) => q.bt.scope(row_shown),
        None => BtScope::Closed,
    }
}
