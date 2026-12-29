//! One action run through the backends.

use crate::app::center::tabs::settings;
use crate::backends::diagnostics::poke_answer::PokeAnswer;
use crate::backends::set::Backends;
use crate::run::worker::op::Op;
use alpheus_common::backends::error::BackendError;
use alpheus_common::backends::result::BResult;

/// Runs an action through the backends. The answer is what the tool said, as a `BResult`.
pub fn perform(b: &Backends, op: &Op) -> BResult<()> {
    match op {
        Op::SetVolume(n, v) => b.sound.set_volume(*n, *v),
        Op::SetDefault(id) => b.sound.set_default(*id),
        Op::SetBrightness(v) => b.brightness.set(*v),
        Op::SetWifi(on) => b.network.set_wifi(*on),
        Op::SetBluetooth(on) => b.bluetooth.set_power(*on),
        Op::BtConnect { mac, on } => b.bluetooth.set_connected(mac, *on),
        Op::SetAirplane(block) => b.airplane.set(*block),
        Op::Vpn { uuid, up } => b.network.vpn_set(uuid, *up),
        Op::WifiEnter(e) => b.network.wifi_enter(e),
        Op::WifiRescan => b.network.rescan(),
        Op::WifiShare(argv) => b.network.share(argv),
        Op::PortalLogin => b.portal.login().map_err(BackendError::Daemon),
        Op::SetDnd(on) => b.notifications.set_dnd(*on),
        Op::SetDndUntil(end) => b.notifications.set_dnd_end(*end),
        Op::ToggleKeepAwake { .. } => b.energy.toggle_keep_awake(),
        Op::SetKbd(device, level) => b.kbd.set(device, *level),
        Op::ToggleMute(node) => b.sound.toggle_mute(*node),
        Op::ToggleNightLight { .. } => b.energy.toggle_night_light(),
        Op::SetProfile(p) => b.energy.set_profile(p),
        Op::Power(a) => b.power.perform(*a),
        Op::PowerEntry(i) => b.power.entry(*i),
        Op::BatteryAsk(full) => b.battery.ask(*full).map_err(BackendError::Daemon),
        Op::TryDisplays(plan) => b.displays.try_(&plan.steps).map_err(BackendError::Daemon),
        Op::NightSet(to) => b.night_light.set(*to).map_err(BackendError::Daemon),
        Op::KeepDisplays => b.displays.keep().map_err(BackendError::Daemon),
        Op::RevertDisplays => b.displays.revert().map_err(BackendError::Daemon),
        Op::ShieldToggle => b.shield.toggle().map_err(BackendError::Daemon),
        Op::ShieldAllow(id) => b.shield.allow(*id).map_err(BackendError::Daemon),
        Op::UnitUser(a, unit) => b.diagnostics.user_action(*a, unit),
        Op::Copy { argv, text } => b.diagnostics.copy(argv, text),
        Op::Settings(op) => settings::settings_answer::ask(&*b.settings, op).map(drop),
        Op::FailedRefresh => match b.poke.failed_refresh() {
            PokeAnswer::Done => Ok(()),
            PokeAnswer::Unreachable(why) => Err(BackendError::Daemon(why)),
        },
    }
}
