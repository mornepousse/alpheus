//! Tests of the battery's chip and tooltip (`chip/mod.rs`): icons, tints, what each setting shows.

use super::super::battery::*;
use crate::layout::bar::lay_out;
use crate::layout::segment::Segment;
use crate::state::bar::Bar;
use crate::state::feed::Feed;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_config::modules::{battery_config::BatteryConfig, battery_visibility::BatteryVisibility};
use alpheus_sources::bluetooth::bt_device::BtDevice;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_vocab::power::battery::BATTERY_FULL;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::peripheral::Peripheral;
use alpheus_vocab::power::peripheral_kind::PeripheralKind;
use alpheus_vocab::power::power_state::PowerState;

// The chip under `module_colors = "none"` (no module takes its hue), shadowing the real one.
/// The laptop's chip beside a `peripherals` module: it reads nothing of `[battery]`.
fn battery(f: &Feed<PowerState>) -> Option<Segment> {
    chip(f, None, ModuleColors::None)
}

/// The devices' batteries, likewise.
fn devices(f: &Feed<PowerState>, c: &BatteryConfig) -> Option<Segment> {
    peripherals(f, c, ModuleColors::None)
}

fn bluetooth(f: &Feed<BtState>) -> Option<Segment> {
    crate::layout::segments::bluetooth(f, &alpheus_config::modules::bluetooth_config::BluetoothConfig::default(), ModuleColors::None)
}

fn on(devices: &[(&str, Option<u8>)]) -> Feed<BtState> {
    Feed::Ready(BtState::On { devices: devices.iter().map(|(n, b)| BtDevice { name: n.to_string(), battery: *b }).collect() })
}

/// A segment alone, laid out: its text (margins removed) and one style code per cell.
fn draw(s: &Segment) -> (String, String) {
    let w = s.width();
    let g = lay_out(std::slice::from_ref(s), w + 2, None);
    (g.text()[1..].trim_end().to_string(), g.styles()[1..1 + w as usize].to_string())
}

fn bar() -> Bar {
    Bar::new(BarConfig::default())
}

fn peripheral(kind: PeripheralKind, name: &str, percent: Option<u8>, low: bool) -> Peripheral {
    Peripheral { kind, name: name.into(), percent, low }
}

#[test]
fn battery_icon_follows_level_and_charge() {
    let b = |percent, charge| Battery { percent, charge };
    assert_eq!(battery_icon(b(93, Charge::Charging)), '\u{f008b}'); // md-battery_charging_90
    assert_eq!(battery_icon(b(93, Charge::Discharging)), '\u{f0082}'); // md-battery_90
    assert_eq!(battery_icon(b(100, Charge::Full)), '\u{f0079}'); // md-battery
    assert_eq!(battery_icon(b(55, Charge::Discharging)), '\u{f007f}'); // md-battery_60
    assert_eq!(battery_icon(b(15, Charge::Discharging)), '\u{f007b}'); // md-battery_20
    assert_eq!(battery_icon(b(3, Charge::Discharging)), '\u{f008e}'); // md-battery_outline
    assert_eq!(battery_icon(b(4, Charge::Charging)), '\u{f089c}'); // md-battery_charging_10
    assert_eq!(battery_icon(b(250, Charge::Unknown)), '\u{f0079}', "out of range: no panic");
}

#[test]
fn battery_colours_charging_normal_low() {
    let laptop =
        |percent, charge| Feed::Ready(PowerState { laptop: Some(Battery { percent, charge }), peripherals: vec![], ..Default::default() });
    assert_eq!(draw(&battery(&laptop(93, Charge::Charging)).unwrap()), ("\u{f008b}  93%".into(), "aaaaaa".into()));
    assert_eq!(draw(&battery(&laptop(55, Charge::Discharging)).unwrap()), ("\u{f007f}  55%".into(), "......".into()));
    assert_eq!(draw(&battery(&laptop(15, Charge::Discharging)).unwrap()), ("\u{f007b}  15%".into(), "wwwwww".into()));
    assert_eq!(draw(&battery(&laptop(15, Charge::Charging)).unwrap()).1, "aaaaaa", "charging wins over low");
    assert_eq!(draw(&battery(&laptop(100, Charge::Full)).unwrap()), ("\u{f0079} 100%".into(), "......".into()));
}

#[test]
fn a_charging_battery_is_green_under_icons_and_full() {
    let laptop =
        |percent, charge| Feed::Ready(PowerState { laptop: Some(Battery { percent, charge }), peripherals: vec![], ..Default::default() });
    let at = |mc, percent, charge| draw(&chip(&laptop(percent, charge), None, mc).unwrap()).1;
    assert_eq!(at(ModuleColors::None, 93, Charge::Charging), "aaaaaa", "None: the accent, as before");
    assert_eq!(at(ModuleColors::Icons, 93, Charge::Charging), "gg....", "Icons: the green icon, the text normal");
    assert_eq!(at(ModuleColors::Full, 93, Charge::Charging), "gggggg", "Full: green icon and text");
    assert_eq!(at(ModuleColors::Icons, 93, Charge::Charging), at(ModuleColors::Icons, 93, Charge::Discharging));
    assert_eq!(at(ModuleColors::Full, 15, Charge::Charging), "gggggg", "charging is green at any level");
    assert_eq!(at(ModuleColors::Icons, 5, Charge::Charging), "gg....");
    assert_eq!(at(ModuleColors::Full, 15, Charge::Discharging), "wwwwww", "discharging low still warns");
}

#[test]
fn a_coarse_peripheral_is_hidden_unless_low_or_critical() {
    // 2026-10-05: BatteryLevel not None means Percentage is not to
    // be trusted (UPower's own words). Default `[battery] coarse = "low"`:
    // hidden, except Low/Critical (`low`), shown as the bare icon in the
    // warn tint.
    let coarse = |low| Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent: None, low };
    let s = |peripherals| Feed::Ready(PowerState { laptop: None, peripherals, ..Default::default() });
    let d = &BatteryConfig::default();
    assert!(devices(&s(vec![coarse(false)]), d).is_none(), "hidden: no percentage and not low");
    assert_eq!(draw(&devices(&s(vec![coarse(true)]), d).unwrap()), ("\u{f037d}".into(), "w".into()), "low: bare icon, warn tint");
    // Alongside a real-percentage peripheral.
    let real = Peripheral { kind: PeripheralKind::Keyboard, name: "Clavier".into(), percent: Some(80), low: false };
    assert_eq!(
        draw(&devices(&s(vec![real, coarse(true)]), d).unwrap()),
        ("\u{f030c} 80% \u{f037d}".into(), ".....ww".into()),
        "a coarse Low peripheral keeps its place after a real one"
    );
}

#[test]
fn peripheral_icon_other_is_a_generic_device_not_the_laptop_battery() {
    // Distinct from BATTERY_FULL (md-battery): a bare "Other" peripheral
    // should not look like a laptop at 100 %.
    assert_eq!(peripheral_icon(PeripheralKind::Other), DEVICE);
    assert_ne!(DEVICE, BATTERY_FULL);
}

#[test]
fn the_battery_chip_is_the_laptop_only() {
    let mouse = Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent: Some(15), low: false };
    let s = |laptop, peripherals| Feed::Ready(PowerState { laptop, peripherals, ..Default::default() });
    let laptop = Some(Battery { percent: 93, charge: Charge::Charging });
    let d = &BatteryConfig::default();
    assert_eq!(draw(&battery(&s(laptop, vec![mouse.clone()])).unwrap()).0, "\u{f008b}  93%");
    assert!(battery(&s(None, vec![mouse.clone()])).is_none(), "a desktop: nothing in the fixed block");
    assert_eq!(draw(&devices(&s(None, vec![mouse]), d).unwrap()), ("\u{f037d} 15%".into(), "wwwww".into()));
    assert!(devices(&s(laptop, vec![]), d).is_none(), "no device: hidden");
    assert!(battery(&Feed::Waiting).is_none() && devices(&Feed::Waiting, d).is_none());
    assert_eq!(draw(&battery(&Feed::Down).unwrap()), ("\u{f0079}    –".into(), "mmmmmm".into()), "down: the chip's width");
    assert!(devices(&Feed::Down, d).is_none(), "the source down is said once, by the battery");
}

/// With no `peripherals` module in the list, the battery's chip holds the devices too, as one
/// segment; a desktop with devices only still shows them there.
#[test]
fn a_battery_without_a_peripherals_module_draws_the_devices() {
    let mouse = Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent: Some(15), low: false };
    let s = |laptop| Feed::Ready(PowerState { laptop, peripherals: vec![mouse.clone()], ..Default::default() });
    let d = &BatteryConfig::default();
    let chip = |f: &Feed<PowerState>| chip(f, Some(d), ModuleColors::None).map(|s| (s.module, draw(&s).0));
    let laptop = Some(Battery { percent: 93, charge: Charge::Discharging });
    assert_eq!(chip(&s(laptop)), Some((ModuleId::Battery, "\u{f0082}  93% \u{f037d} 15%".into())));
    assert_eq!(chip(&s(None)), Some((ModuleId::Battery, "\u{f037d} 15%".into())));
}

/// `[battery] peripherals` on a real-percentage peripheral: "always" (default) shows it whatever the
/// level, "low" only below 20 %, "never" hides it outright. `[battery] coarse` on a peripheral with
/// only a coarse `BatteryLevel`: "always" shows the bare icon whatever the level (warn tint only
/// when low), "low" (default) only when Low or Critical, "never" hides it outright.
#[test]
fn peripherals_follow_their_settings() {
    use BatteryVisibility::{Always, Low, Never};
    let mouse = |percent, low| Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent, low };
    let feed = |p| Feed::Ready(PowerState { laptop: None, peripherals: vec![p], ..Default::default() });
    let icon = "\u{f037d}";
    // (visibility, percentage, expected text: None when hidden)
    let percent = [
        (Always, 100, Some("\u{f037d} 100%")),
        (Always, 80, Some("\u{f037d} 80%")),
        (Always, 15, Some("\u{f037d} 15%")),
        (Low, 80, None),
        (Low, 15, Some("\u{f037d} 15%")),
        (Never, 80, None),
        (Never, 15, None),
    ];
    for (peripherals, p, text) in percent {
        let shown = devices(&feed(mouse(Some(p), false)), &BatteryConfig { peripherals, ..BatteryConfig::default() });
        assert_eq!(shown.map(|s| draw(&s).0), text.map(String::from), "peripherals {peripherals:?} at {p} %");
    }
    // (visibility, Low or Critical, expected text and tint: None when hidden)
    let coarse = [
        (Always, false, Some((icon, "."))),
        (Always, true, Some((icon, "w"))),
        (Low, false, None),
        (Low, true, Some((icon, "w"))),
        (Never, false, None),
        (Never, true, None),
    ];
    for (coarse, low, expected) in coarse {
        let shown = devices(&feed(mouse(None, low)), &BatteryConfig { coarse, ..BatteryConfig::default() });
        let expected = expected.map(|(t, m)| (t.to_string(), m.to_string()));
        assert_eq!(shown.map(|s| draw(&s)), expected, "coarse {coarse:?}, low {low}");
    }
}

/// Low battery is warn, critical (below CRITICAL, 10 %) is error — the laptop, a
/// peripheral with a percentage, a Bluetooth device alike. Charging still wins.
#[test]
fn battery_low_is_warn_and_critical_is_error() {
    let laptop =
        |percent, charge| Feed::Ready(PowerState { laptop: Some(Battery { percent, charge }), peripherals: vec![], ..Default::default() });
    let d = &BatteryConfig::default();
    assert_eq!(draw(&battery(&laptop(10, Charge::Discharging)).unwrap()).1, "wwwwww", "10 %: still only low");
    assert_eq!(draw(&battery(&laptop(9, Charge::Discharging)).unwrap()).1, "eeeeee", "9 %: critical");
    assert_eq!(draw(&battery(&laptop(9, Charge::Charging)).unwrap()).1, "aaaaaa", "charging wins over critical");
    let mouse = |percent| Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent: Some(percent), low: false };
    let s = Feed::Ready(PowerState { laptop: None, peripherals: vec![mouse(9), mouse(10)], ..Default::default() });
    assert_eq!(draw(&devices(&s, d).unwrap()).1, "eeeewwwwww", "each peripheral on its own");
    assert_eq!(draw(&bluetooth(&on(&[("CasqueBT", Some(9))])).unwrap()).1, "aa........eee", "Bluetooth: critical");
    assert_eq!(CRITICAL, 10);
}

#[test]
fn the_battery_tooltip_names_kinds_never_devices() {
    let mut b = bar();
    b.battery = Feed::Ready(PowerState {
        laptop: Some(Battery { percent: 60, charge: Charge::Discharging }),
        peripherals: vec![peripheral(PeripheralKind::Mouse, "Kettle MX", Some(40), false)],
        ..Default::default()
    });
    let text = tooltip(&b).expect("a tooltip");
    assert_eq!(text, "Battery 60 %, discharging · Mouse 40 %");
    assert!(!text.contains("Kettle"), "{text}");
    // A coarse-only peripheral follows `[battery] coarse` as the bar does: hidden at its default
    // unless low, shown (without a figure) when the setting shows it.
    b.battery = Feed::Ready(PowerState {
        laptop: Some(Battery { percent: 80, charge: Charge::Charging }),
        peripherals: vec![peripheral(PeripheralKind::Keyboard, "Kettle K2", None, false)],
        ..Default::default()
    });
    assert_eq!(tooltip(&b).as_deref(), Some("Battery 80 %, charging"));
    b.config.battery.coarse = BatteryVisibility::Always;
    assert_eq!(tooltip(&b).as_deref(), Some("Battery 80 %, charging · Keyboard"));
    b.battery = Feed::Ready(PowerState {
        laptop: None,
        peripherals: vec![
            peripheral(PeripheralKind::Headset, "Kettle H", None, true),
            peripheral(PeripheralKind::Other, "Kettle", Some(9), false),
        ],
        ..Default::default()
    });
    assert_eq!(tooltip(&b).as_deref(), Some("Headset low · Device 9 %"));
    b.config.battery.peripherals = BatteryVisibility::Never;
    b.config.battery.coarse = BatteryVisibility::Never;
    assert_eq!(tooltip(&b), None, "nothing drawn, nothing said");
    b.battery =
        Feed::Ready(PowerState { laptop: Some(Battery { percent: 100, charge: Charge::Full }), peripherals: vec![], ..Default::default() });
    assert_eq!(tooltip(&b).as_deref(), Some("Battery 100 %, full"));
    b.battery = Feed::Ready(PowerState {
        laptop: Some(Battery { percent: 79, charge: Charge::PendingCharge }),
        peripherals: vec![],
        ..Default::default()
    });
    assert_eq!(tooltip(&b).as_deref(), Some("Battery 79 %, plugged in"));
    b.battery = Feed::Ready(PowerState {
        laptop: Some(Battery { percent: 50, charge: Charge::Unknown }),
        peripherals: vec![],
        ..Default::default()
    });
    assert_eq!(tooltip(&b).as_deref(), Some("Battery 50 %"));
    b.battery = Feed::Down;
    assert_eq!(tooltip(&b).as_deref(), Some("Battery unavailable"));
}

#[test]
fn the_battery_tooltip_appends_watts_and_remaining_time_when_known() {
    let mut b = bar();
    b.battery = Feed::Ready(PowerState {
        laptop: Some(Battery { percent: 60, charge: Charge::Discharging }),
        rate_dw: Some(124),
        time_left_s: Some(12_000),
        ..Default::default()
    });
    assert_eq!(tooltip(&b).as_deref(), Some("Battery 60 %, discharging, 12.4 W, 3h 20m"));
    assert_eq!(format_duration(7_200), "2h");
    assert_eq!(format_duration(2_520), "42m");
}
