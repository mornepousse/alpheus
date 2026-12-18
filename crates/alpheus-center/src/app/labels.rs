//! The words of the control center's actions and the domain each read answers: pure functions over
//! `Op` and `Update`, kept out of `mod.rs`.
//!
//! Never: read the `App`, run anything or draw.
//!
//! See: docs/features/control-center.md.

use super::worker::{Domain, Op, Update};
use super::{ToggleId, toggle_label};
use crate::backends::UnitAction;

/// The word that starts an action's failure message (`Volume: ...`).
pub(super) fn op_label(op: &Op) -> String {
    match op {
        Op::SetVolume(..) => "Volume".into(),
        Op::SetDefault(_) => "Default device".into(),
        Op::SetBrightness(_) => "Brightness".into(),
        Op::SetWifi(_) => toggle_label(ToggleId::Wifi).into(),
        Op::SetBluetooth(_) | Op::BtConnect { .. } => toggle_label(ToggleId::Bluetooth).into(),
        Op::SetAirplane(_) => toggle_label(ToggleId::Airplane).into(),
        Op::Vpn { .. } => "VPN".into(),
        Op::WifiEnter(_) | Op::WifiRescan | Op::WifiShare(_) => "Wi-Fi".into(),
        Op::PortalLogin => "Log in".into(),
        Op::SetDnd(_) | Op::SetDndUntil(_) => toggle_label(ToggleId::Dnd).into(),
        Op::ToggleKeepAwake { .. } => toggle_label(ToggleId::KeepAwake).into(),
        Op::SetKbd(..) => "Keyboard backlight".into(),
        Op::ToggleMute(_) => "Mute".into(),
        Op::ToggleNightLight { .. } => toggle_label(ToggleId::NightLight).into(),
        Op::SetProfile(_) => "Power profile".into(),
        Op::Power(a) => a.label().into(),
        Op::BatteryAsk(_) => "Battery".into(),
        Op::PowerEntry(_) => "Power menu".into(),
        Op::TryDisplays(_) | Op::KeepDisplays | Op::RevertDisplays => "Displays".into(),
        Op::ShieldToggle => toggle_label(ToggleId::Shield).into(),
        Op::ShieldAllow(_) => "USB device".into(),
        Op::VoiceSet(_) => "Voice".into(),
        Op::VoiceSample => "Sample".into(),
        Op::Settings(_) => "Settings".into(),
        Op::NightSet(_) => "Night light".into(),
        Op::UnitUser(UnitAction::Restart, _) => "Restart".into(),
        Op::UnitUser(UnitAction::ResetFailed, _) => "Reset failed".into(),
        Op::FailedRefresh => "Failed units".into(),
        Op::Copy { .. } => "Copy".into(),
    }
}

/// Domain re-read by an update (none for an action's response).
pub(super) fn update_domain(u: &Update) -> Option<Domain> {
    Some(match u {
        Update::Volume(_) => Domain::Volume,
        Update::Brightness(_) => Domain::Brightness,
        Update::Network(_) => Domain::Network,
        Update::Bluetooth(_) => Domain::Bluetooth,
        Update::Paired(_) => Domain::Paired,
        Update::Dnd(_) => Domain::Dnd,
        Update::Kbd(_) => Domain::KbdBacklight,
        Update::NightQuick(_) => Domain::NightQuick,
        Update::KeepAwake(_) => Domain::KeepAwake,
        Update::Profiles(_) => Domain::Profiles,
        Update::Audio(_) => Domain::Audio,
        Update::Displays(_) => Domain::Displays,
        Update::Battery(_) => Domain::Battery,
        Update::Shield(_) => Domain::Shield,
        Update::NightAuto(_) => Domain::NightAuto,
        Update::Voice(_) => Domain::Voice,
        Update::Settings(_) => Domain::Settings,
        Update::Airplane(_) => Domain::Airplane,
        Update::Vpn(_) => Domain::Vpn,
        Update::Wifi(_) | Update::Portal(_) => Domain::Wifi,
        Update::Failed(..) => Domain::Failed,
        Update::Health(_) => Domain::Health,
        Update::Done(..) | Update::SettingsAnswer(..) | Update::Superseded(_) | Update::Diag(..) | Update::Poke(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_operation_reads_power_profile() {
        assert_eq!(op_label(&Op::SetProfile("balanced".into())), "Power profile");
    }
}
