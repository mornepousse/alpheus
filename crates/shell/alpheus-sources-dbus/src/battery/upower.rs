//! UPower's reader: the laptop's display device and the peripherals with their own battery.
//!
//! Never: start a service but UPower, once per bus session and only when the battery is wanted (docs/decisions.md,
//! "UPower is the one service the daemon may start"); read a peripheral's serial or address.
//! See: docs/features/bar.md (the battery module), docs/features/notifications.md (the alerts)

use crate::battery::limitable::Limitable;

use crate::wire::bus::Bus;
use crate::wire::names::UPOWER;
use crate::wire::outage::optional;
use crate::wire::props::Props;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::charge_limit::ChargeLimit;
use alpheus_vocab::power::peripheral::Peripheral;
use alpheus_vocab::power::peripheral_kind::PeripheralKind;
use alpheus_vocab::power::power_state::PowerState;
use std::io;

pub const PATH: &str = "/org/freedesktop/UPower";
pub const DISPLAY_DEVICE: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
pub const DEVICE: &str = "org.freedesktop.UPower.Device";

// UpDeviceKind.
const LINE_POWER: i64 = 1;
const BATTERY: i64 = 2;
const MOUSE: i64 = 5;
const KEYBOARD: i64 = 6;
const GAMING_INPUT: i64 = 12;
const HEADSET: i64 = 17;
const HEADPHONES: i64 = 19;

// UpDeviceLevel (up-types.h): BatteryLevel only ever carries Unknown, None,
// Low, Critical, Normal, High or Full. None means Percentage is a real
// reading (every laptop battery and most peripherals report it, explicitly
// or by leaving the property at its default); the others mean Percentage
// "should be ignored" (confirmed on a real workstation, 2026-10-05: a
// Logitech G602 reports Percentage 100 and BatteryLevel 8/Full).
const LEVEL_NONE: i64 = 1;
const LEVEL_LOW: i64 = 3;
const LEVEL_CRITICAL: i64 = 4;
/// Below Critical: the level at which the system takes action.
const LEVEL_ACTION: i64 = 5;

/// UpDeviceState.
fn charge(state: Option<i64>) -> Charge {
    match state {
        Some(1) => Charge::Charging,
        Some(2 | 3 | 6) => Charge::Discharging,
        Some(4) => Charge::Full,
        Some(5) => Charge::PendingCharge,
        _ => Charge::Unknown,
    }
}

fn percent(p: &Props) -> u8 {
    p.float("Percentage").unwrap_or(0.0).round().clamp(0.0, 100.0) as u8
}

/// A peripheral's charge from its `BatteryLevel`: `(percent, low)`. The
/// property absent reads as `None`, same as an explicit `LEVEL_NONE` (e.g.
/// the fake bus's other fixtures, and UPower's own default for a device
/// that doesn't support it): `Percentage` is trusted. Any other level is
/// too coarse for a number — kept only when Low or Critical
/// (2026-10-05): the bar then shows the icon alone, in the error tint.
fn peripheral_charge(p: &Props) -> (Option<u8>, bool) {
    match p.int("BatteryLevel") {
        None | Some(LEVEL_NONE) => (Some(percent(p)), false),
        Some(LEVEL_LOW | LEVEL_CRITICAL | LEVEL_ACTION) => (None, true),
        Some(_) => (None, false),
    }
}

fn kind(t: i64) -> PeripheralKind {
    match t {
        MOUSE => PeripheralKind::Mouse,
        KEYBOARD => PeripheralKind::Keyboard,
        HEADSET | HEADPHONES => PeripheralKind::Headset,
        GAMING_INPUT => PeripheralKind::Gamepad,
        _ => PeripheralKind::Other,
    }
}

/// The one activation (module doc of `dbus`): UPower has no owner and the battery is wanted, so it is
/// asked for once. Logged with fixed words only; the name appearing is what brings the battery in.
pub fn activate_if_absent(bus: &mut dyn Bus, log: &mut dyn FnMut(&str)) {
    if !matches!(bus.owner(UPOWER), Ok(None)) {
        return;
    }
    match bus.start_upower() {
        Ok(()) => log("upower: activation asked"),
        Err(e) => log(&format!("upower: activation failed ({})", error_name(&e))),
    }
}

/// A call's error as a fixed word: its D-Bus error name, `timeout`, or `error`; never its message.
fn error_name(e: &io::Error) -> String {
    if e.kind() == io::ErrorKind::TimedOut {
        return "timeout".into();
    }
    let text = e.to_string();
    let name = text.split(':').next().unwrap_or("");
    let plain = name.contains('.') && name.len() <= 96 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
    if plain { name.to_string() } else { "error".into() }
}

#[cfg(test)]
pub fn read(bus: &mut dyn Bus) -> io::Result<PowerState> {
    read_limitable(bus).map(|r| r.0)
}

pub fn read_limitable(bus: &mut dyn Bus) -> io::Result<(PowerState, Option<Limitable>)> {
    // Every call below goes to UPower's unique name: never an activation.
    let Some(up) = bus.owner(UPOWER)? else { return Ok((PowerState::default(), None)) };
    let d = bus.get_all(&up, DISPLAY_DEVICE, DEVICE)?;
    let laptop = (d.bool("IsPresent") == Some(true) && d.int("Type") == Some(BATTERY))
        .then(|| Battery { percent: percent(&d), charge: charge(d.int("State")) });
    let rate_dw = laptop.and_then(|_| energy_rate_dw(&d));
    let time_left_s = laptop.and_then(|b| remaining_seconds(&d, b.charge));
    let mut peripherals = Vec::new();
    let mut on_mains = None;
    // (path, enabled, props) of the present batteries UPower can limit.
    let mut limitable: Vec<(String, bool, Props)> = Vec::new();
    for path in bus.enumerate_devices(&up)? {
        let Some(p) = optional(bus.get_all(&up, &path, DEVICE))? else { continue };
        let t = p.int("Type").unwrap_or(0);
        if t == LINE_POWER {
            on_mains = Some(on_mains == Some(true) || p.bool("Online") == Some(true));
        } else if t == BATTERY && p.bool("IsPresent") != Some(false) && p.bool("ChargeThresholdSupported") == Some(true) {
            limitable.push((path, p.bool("ChargeThresholdEnabled") == Some(true), p));
            continue;
        }
        if t == LINE_POWER || t == BATTERY || p.bool("PowerSupply") == Some(true) || p.bool("IsPresent") == Some(false) {
            continue;
        }
        // A Bluetooth device: its battery is the Bluetooth module's.
        if p.str("NativePath").is_some_and(|n| n.starts_with("/org/bluez/")) {
            continue;
        }
        let (percent, low) = peripheral_charge(&p);
        peripherals.push(Peripheral { kind: kind(t), name: p.str("Model").unwrap_or("").to_string(), percent, low });
    }
    peripherals.sort_by(|a, b| a.name.cmp(&b.name));
    limitable.sort_by(|a, b| a.0.cmp(&b.0));
    let limit = limitable.first().map(|(_, _, p)| ChargeLimit {
        limited: limitable.iter().all(|l| l.1),
        start: threshold(p, "ChargeStartThreshold"),
        end: threshold(p, "ChargeEndThreshold"),
        health: p.float("Capacity").map(|c| c.round().clamp(0.0, 100.0) as u8).filter(|&h| h > 0),
        cycles: p.int("ChargeCycles").and_then(|c| u32::try_from(c).ok()),
        one_shot: false,
    });
    let limitable =
        limit.is_some().then(|| Limitable { owner: up, batteries: limitable.into_iter().map(|(path, on, _)| (path, on)).collect() });
    Ok((PowerState { laptop, peripherals, limit, on_mains, rate_dw, time_left_s }, limitable))
}

/// Instantaneous power rate in tenths of a watt (`EnergyRate` in W); None when <= 0.05 W or non-finite.
fn energy_rate_dw(p: &Props) -> Option<u16> {
    let watts = p.float("EnergyRate")?;
    if !watts.is_finite() || watts <= 0.05 {
        return None;
    }
    Some((watts * 10.0).round().clamp(1.0, f64::from(u16::MAX)) as u16)
}

/// Seconds until empty (discharging) or full (charging); None when absent, under 60 s, or in another state.
fn remaining_seconds(p: &Props, state: Charge) -> Option<u32> {
    let key = match state {
        Charge::Discharging => "TimeToEmpty",
        Charge::Charging => "TimeToFull",
        _ => return None,
    };
    p.int(key).and_then(|s| u32::try_from(s).ok()).filter(|&s| s >= 60)
}

/// A threshold in `1..=100`; 0 (UPower's default) and anything above are "unknown".
fn threshold(p: &Props, key: &str) -> Option<u8> {
    p.int(key).filter(|v| (1..=100).contains(v)).map(|v| v as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::fake_bus::FakeBus;
    use crate::wire::prop::Prop;

    const MOUSE: &str = "/org/freedesktop/UPower/devices/battery_hidpp_battery_1";

    #[test]
    fn the_workstation_battery_charging_and_its_mouse() {
        // The recorded mouse is the real G602 case (2026-10-05):
        // Percentage 100 but BatteryLevel 8 (Full) — a coarse reading,
        // hidden (no `low`).
        let mut bus = FakeBus::workstation();
        assert_eq!(
            read(&mut bus).unwrap(),
            PowerState {
                laptop: Some(Battery { percent: 92, charge: Charge::Charging }),
                peripherals: vec![Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent: None, low: false }],
                limit: Some(ChargeLimit {
                    limited: false,
                    start: Some(75),
                    end: Some(80),
                    health: Some(82),
                    cycles: Some(243),
                    one_shot: false
                }),
                on_mains: Some(true),
                rate_dw: None,
                time_left_s: None,
            }
        );
    }

    #[test]
    fn energy_rate_and_remaining_time_follow_charge_state() {
        let mut bus = FakeBus::workstation();
        let set = |bus: &mut FakeBus, k: &str, v: Prop| {
            bus.props_mut(DISPLAY_DEVICE, DEVICE).0.insert(k.into(), v);
        };
        // Discharging: reads EnergyRate and TimeToEmpty (ignores TimeToFull).
        set(&mut bus, "State", Prop::Int(2));
        set(&mut bus, "EnergyRate", Prop::Float(12.36));
        set(&mut bus, "TimeToEmpty", Prop::Int(12_000));
        set(&mut bus, "TimeToFull", Prop::Int(900));
        let st = read(&mut bus).unwrap();
        assert_eq!((st.rate_dw, st.time_left_s), (Some(124), Some(12_000)));

        // Charging: reads TimeToFull (ignores TimeToEmpty).
        set(&mut bus, "State", Prop::Int(1));
        let st = read(&mut bus).unwrap();
        assert_eq!((st.rate_dw, st.time_left_s), (Some(124), Some(900)));

        // Under 60 s or Full: remaining time is hidden; zero rate is hidden.
        set(&mut bus, "TimeToFull", Prop::Int(45));
        assert_eq!(read(&mut bus).unwrap().time_left_s, None);
        set(&mut bus, "State", Prop::Int(4));
        set(&mut bus, "EnergyRate", Prop::Float(0.02));
        let st = read(&mut bus).unwrap();
        assert_eq!((st.rate_dw, st.time_left_s), (None, None));
    }

    #[test]
    fn a_remaining_time_under_a_minute_is_dropped() {
        let mut bus = FakeBus::workstation();
        let mut set = |k: &str, v: Prop| {
            bus.props_mut(DISPLAY_DEVICE, DEVICE).0.insert(k.into(), v);
            read(&mut bus).unwrap().time_left_s
        };
        for (state, key) in [(2, "TimeToEmpty"), (1, "TimeToFull")] {
            set("State", Prop::Int(state));
            for (seconds, shown) in [(0, None), (59, None), (60, Some(60))] {
                assert_eq!(set(key, Prop::Int(seconds)), shown, "{key} {seconds}");
            }
        }
    }

    #[test]
    fn a_coarse_battery_level_hides_the_percentage_low_and_critical_keep_it_as_a_bare_flag() {
        let mut bus = FakeBus::workstation();
        for (level, expected) in [
            (0, (None, false)),      // Unknown
            (1, (Some(100), false)), // None: Percentage trusted
            (2, (None, false)),      // Discharging (coarse, not low)
            (3, (None, true)),       // Low
            (4, (None, true)),       // Critical
            (5, (None, true)),       // Action (below Critical)
            (6, (None, false)),      // Normal
            (7, (None, false)),      // High
            (8, (None, false)),      // Full
        ] {
            bus.props_mut(MOUSE, DEVICE).0.insert("BatteryLevel".into(), Prop::Int(level));
            let p = &read(&mut bus).unwrap().peripherals[0];
            assert_eq!((p.percent, p.low), expected, "BatteryLevel {level}");
        }
    }

    #[test]
    fn battery_level_absent_trusts_the_percentage() {
        let mut bus = FakeBus::workstation();
        bus.props_mut(MOUSE, DEVICE).0.remove("BatteryLevel");
        let p = &read(&mut bus).unwrap().peripherals[0];
        assert_eq!((p.percent, p.low), (Some(100), false));
    }

    #[test]
    fn charge_states_and_out_of_range_levels() {
        let mut bus = FakeBus::workstation();
        for (state, charge) in [
            (1, Charge::Charging),
            (2, Charge::Discharging),
            (3, Charge::Discharging),
            (4, Charge::Full),
            (5, Charge::PendingCharge),
            (6, Charge::Discharging),
            (0, Charge::Unknown),
        ] {
            bus.props_mut(DISPLAY_DEVICE, DEVICE).0.insert("State".into(), Prop::Int(state));
            assert_eq!(read(&mut bus).unwrap().laptop.map(|b| b.charge), Some(charge), "State {state}");
        }
        for (raw, percent) in [(100.4, 100), (-3.0, 0), (19.5, 20), (250.0, 100)] {
            bus.props_mut(DISPLAY_DEVICE, DEVICE).0.insert("Percentage".into(), Prop::Float(raw));
            assert_eq!(read(&mut bus).unwrap().laptop.map(|b| b.percent), Some(percent), "Percentage {raw}");
        }
    }

    #[test]
    fn a_desktop_has_no_laptop_battery_bluetooth_devices_are_left_out() {
        let mut bus = FakeBus::workstation();
        bus.props_mut(DISPLAY_DEVICE, DEVICE).0.insert("IsPresent".into(), Prop::Bool(false));
        assert_eq!(read(&mut bus).unwrap().laptop, None);
        bus.props_mut(MOUSE, DEVICE).0.insert("NativePath".into(), Prop::Str("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_02".into()));
        assert!(read(&mut bus).unwrap().peripherals.is_empty(), "shown by the Bluetooth module");
    }

    const AC: &str = "/org/freedesktop/UPower/devices/line_power_AC";
    const BAT0: &str = "/org/freedesktop/UPower/devices/battery_BAT0";
    const BAT1: &str = "/org/freedesktop/UPower/devices/battery_BAT1";

    fn limit(bus: &mut FakeBus) -> Option<ChargeLimit> {
        read(bus).unwrap().limit
    }

    #[test]
    fn the_workstation_battery_reads_its_limit_health_and_mains() {
        let mut bus = FakeBus::workstation(); // BAT0: supported, not enabled, 75/80, Capacity 81.9, 243 cycles; AC online
        let (state, l) = read_limitable(&mut bus).unwrap();
        assert_eq!(
            state.limit,
            Some(ChargeLimit { limited: false, start: Some(75), end: Some(80), health: Some(82), cycles: Some(243), one_shot: false })
        );
        assert_eq!(state.on_mains, Some(true));
        let l = l.unwrap();
        assert_eq!(l.batteries, [(BAT0.to_string(), false)]);
        assert!(l.owner.starts_with(':'));
    }

    #[test]
    fn no_limit_when_unsupported_or_absent_and_no_extra_call() {
        let mut bus = FakeBus::workstation();
        let before = {
            read(&mut bus).unwrap();
            std::mem::take(&mut bus.calls)
        };
        assert_eq!(
            before[..3],
            [
                "GetNameOwner org.freedesktop.UPower",
                "GetAll :1.11 /org/freedesktop/UPower/devices/DisplayDevice org.freedesktop.UPower.Device",
                "EnumerateDevices :1.11"
            ]
        );
        assert_eq!(before.len(), 3 + bus.devices.len(), "one GetAll per device, nothing more");
        bus.props_mut(BAT0, DEVICE).0.insert("ChargeThresholdSupported".into(), Prop::Bool(false));
        let (state, l) = read_limitable(&mut bus).unwrap();
        assert_eq!((state.limit, l), (None, None));
        bus.props.remove(&(BAT0.to_string(), DEVICE.to_string()));
        let (state, l) = read_limitable(&mut bus).unwrap();
        assert_eq!((state.limit, l), (None, None));
    }

    #[test]
    fn thresholds_health_and_cycles_edges() {
        let mut bus = FakeBus::workstation();
        let set = |bus: &mut FakeBus, k: &str, v: Prop| {
            bus.props_mut(BAT0, DEVICE).0.insert(k.into(), v);
        };
        set(&mut bus, "ChargeStartThreshold", Prop::Int(0));
        assert_eq!(limit(&mut bus).unwrap().start, None);
        set(&mut bus, "ChargeStartThreshold", Prop::Int(75));
        for end in [0, 101] {
            set(&mut bus, "ChargeEndThreshold", Prop::Int(end));
            assert_eq!(limit(&mut bus).unwrap().end, None, "end {end}");
        }
        set(&mut bus, "ChargeEndThreshold", Prop::Int(100));
        assert_eq!(limit(&mut bus).unwrap().end, Some(100));
        set(&mut bus, "Capacity", Prop::Float(0.0));
        assert_eq!(limit(&mut bus).unwrap().health, None);
        set(&mut bus, "ChargeCycles", Prop::Int(-1));
        assert_eq!(limit(&mut bus).unwrap().cycles, None);
        bus.props_mut(BAT0, DEVICE).0.remove("ChargeCycles");
        assert_eq!(limit(&mut bus).unwrap().cycles, None);
    }

    #[test]
    fn limited_only_when_every_limitable_battery_is() {
        let mut bus = FakeBus::workstation();
        bus.with_second_battery();
        bus.devices.reverse(); // BAT1 enumerated before BAT0: the read sorts by path
        bus.props_mut(BAT0, DEVICE).0.insert("ChargeThresholdEnabled".into(), Prop::Bool(true));
        assert!(!limit(&mut bus).unwrap().limited);
        bus.props_mut(BAT1, DEVICE).0.insert("ChargeThresholdEnabled".into(), Prop::Bool(true));
        assert!(limit(&mut bus).unwrap().limited);
        bus.props_mut(BAT1, DEVICE).0.insert("ChargeStartThreshold".into(), Prop::Int(40));
        let (state, l) = read_limitable(&mut bus).unwrap();
        assert_eq!(state.limit.unwrap().start, Some(75), "thresholds from the first");
        assert_eq!(l.unwrap().batteries, [(BAT0.to_string(), true), (BAT1.to_string(), true)]);
    }

    #[test]
    fn an_absent_battery_does_not_count_for_the_limit() {
        let mut bus = FakeBus::workstation();
        bus.with_second_battery();
        bus.props_mut(BAT0, DEVICE).0.insert("ChargeThresholdEnabled".into(), Prop::Bool(true));
        bus.props_mut(BAT1, DEVICE).0.insert("IsPresent".into(), Prop::Bool(false));
        let (state, l) = read_limitable(&mut bus).unwrap();
        assert!(state.limit.unwrap().limited, "the absent battery is not limitable");
        assert_eq!(l.unwrap().batteries, [(BAT0.to_string(), true)]);
    }

    #[test]
    fn on_mains_is_any_line_power_online() {
        let mut bus = FakeBus::workstation();
        bus.props_mut(AC, DEVICE).0.insert("Online".into(), Prop::Bool(false));
        bus.with_second_line_power(true);
        assert_eq!(read(&mut bus).unwrap().on_mains, Some(true));
        bus.with_second_line_power(false);
        assert_eq!(read(&mut bus).unwrap().on_mains, Some(false));
        bus.props.remove(&(AC.to_string(), DEVICE.to_string()));
        bus.props.remove(&("/org/freedesktop/UPower/devices/line_power_ucsi_source_psy_USBC000o001".to_string(), DEVICE.to_string()));
        assert_eq!(read(&mut bus).unwrap().on_mains, None);
    }

    #[test]
    fn a_pending_state_on_mains_is_still_on_mains() {
        let mut bus = FakeBus::workstation();
        for state in [5, 6] {
            bus.props_mut(DISPLAY_DEVICE, DEVICE).0.insert("State".into(), Prop::Int(state));
            assert_eq!(read(&mut bus).unwrap().on_mains, Some(true), "State {state}");
        }
    }

    #[test]
    fn upower_absent_only_asks_who_owns_the_name() {
        let mut bus = FakeBus::empty();
        assert_eq!(read(&mut bus).unwrap(), PowerState::default());
        assert_eq!(bus.calls, ["GetNameOwner org.freedesktop.UPower"]);
    }
}
