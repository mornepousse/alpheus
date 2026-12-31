//! The recorded workstation: the fake services' unique names, its devices and what its battery reads as.

use crate::battery::limitable::Limitable;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::charge_limit::ChargeLimit;
use alpheus_vocab::power::peripheral::Peripheral;
use alpheus_vocab::power::peripheral_kind::PeripheralKind;
use alpheus_vocab::power::power_state::PowerState;

/// Unique names of the recorded services: what `owner` (GetNameOwner) answers.
pub const NM_OWNER: &str = ":1.10";
pub const UPOWER_OWNER: &str = ":1.11";
pub const BLUEZ_OWNER: &str = ":1.12";
pub const POWER_OWNER: &str = ":1.13";
pub const SYSTEMD_OWNER: &str = ":1.14";

/// Synthesized around the recording (it has no device objects): a wired device, and the Wi-Fi
/// device of the recorded Wi-Fi connection (ActiveConnection/9).
pub const WIRED_DEVICE: &str = "/org/freedesktop/NetworkManager/Devices/1";
pub const WIFI_DEVICE: &str = "/org/freedesktop/NetworkManager/Devices/5";
pub const AP: &str = "/org/freedesktop/NetworkManager/AccessPoint";

/// What reading the recorded workstation's UPower gives.
pub fn workstation_battery() -> PowerState {
    // The recorded mouse is the real G602 case: BatteryLevel 8 (Full),
    // its Percentage not trusted — hidden (2026-10-05).
    PowerState {
        laptop: Some(Battery { percent: 92, charge: Charge::Charging }),
        peripherals: vec![Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent: None, low: false }],
        limit: Some(ChargeLimit { limited: false, start: Some(75), end: Some(80), health: Some(82), cycles: Some(243), one_shot: false }),
        on_mains: Some(true),
        rate_dw: None,
        time_left_s: None,
    }
}

/// What the recorded workstation's UPower leaves for the keeper: its owner, and BAT0 with the limit off.
pub fn workstation_charge() -> Limitable {
    Limitable { owner: UPOWER_OWNER.into(), batteries: vec![("/org/freedesktop/UPower/devices/battery_BAT0".into(), false)] }
}
