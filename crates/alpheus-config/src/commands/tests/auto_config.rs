use crate::bar::bar_config::BarConfig;
use crate::bar::needs::Needs;
use crate::commands::auto_config::AutoConfig;
use crate::commands::night_light_config::NightLightConfig;
use crate::commands::place::Place;
use crate::commands::shield_auto::ShieldAuto;

const SHIELD: &str = "[shield]\nflag = \"/run/x\"\non = [\"a\"]\noff = [\"b\"]\n";

fn auto(text: &str) -> Result<AutoConfig, String> {
    BarConfig::from_text(text).map(|c| c.auto)
}

#[test]
fn absent_table_is_all_off() {
    let c = BarConfig::from_text("").unwrap();
    assert_eq!(c.auto, AutoConfig::default());
    assert_eq!(c.auto.needs(), Needs::NONE);
}

#[test]
fn full_table_parses() {
    let c = auto(&format!(
        "{SHIELD}[auto]\nnight_light = {{ latitude = 48.85, longitude = 2.35, temperature = 4000 }}\n\
             power_saver = 20\nshield = {{ trusted_wifi = [\"Home\", \"Office\"] }}\nheadset_pause = true\n"
    ))
    .unwrap();
    let night = c.night_light.unwrap();
    assert_eq!(night.place, Place::Sun { latitude: 48.85, longitude: 2.35 });
    assert_eq!(night.temperature, 4000);
    assert_eq!(c.power_saver, Some(20));
    assert_eq!(c.shield.unwrap().trusted_wifi, ["Home", "Office"]);
    assert!(c.headset_pause);
}

#[test]
fn empty_night_light_takes_the_defaults() {
    let night = auto("[auto]\nnight_light = {}").unwrap().night_light.unwrap();
    assert_eq!(night.place, Place::Hours { from: 21 * 60, to: 7 * 60 });
    assert_eq!(night.temperature, 4000);
    let night = auto("[auto]\nnight_light = { from = \"22:30\", to = \"06:05\" }").unwrap().night_light.unwrap();
    assert_eq!(night.place, Place::Hours { from: 22 * 60 + 30, to: 6 * 60 + 5 });
}

#[test]
fn errors_name_the_key() {
    let cases = [
        ("power_saver = 4", "auto.power_saver: 5 to 50"),
        ("power_saver = 51", "auto.power_saver: 5 to 50"),
        ("night_light = { temperature = 900 }", "auto.night_light.temperature: 1000 to 6499"),
        ("night_light = { temperature = 6500 }", "auto.night_light.temperature: 1000 to 6499"),
        ("night_light = { latitude = 48.0 }", "auto.night_light: latitude and longitude go together"),
        ("night_light = { longitude = 48.0 }", "auto.night_light: latitude and longitude go together"),
        ("night_light = { latitude = 91.0, longitude = 0.0 }", "auto.night_light.latitude: -90 to 90"),
        ("night_light = { latitude = 0.0, longitude = 181.0 }", "auto.night_light.longitude: -180 to 180"),
        ("night_light = { from = \"25:00\" }", "auto.night_light.from: HH:MM"),
        ("night_light = { to = \"7:5\" }", "auto.night_light.to: HH:MM"),
        ("night_light = { from = \"21:00\", to = \"21:00\" }", "auto.night_light: from and to must differ"),
        ("night_light = { from = \"07:00\" }", "auto.night_light: from and to must differ"),
        (
            "night_light = { latitude = 1.0, longitude = 1.0, from = \"20:00\" }",
            "auto.night_light: latitude and longitude, or from and to, not both",
        ),
        ("shield = { trusted_wifi = [] }", "auto.shield needs [shield]"),
    ];
    for (line, want) in cases {
        // A refusal the parser gives a place for also names its line (`config::at_line`).
        let e = auto(&format!("[auto]\n{line}")).unwrap_err();
        assert_eq!(e.strip_suffix(", line 2").unwrap_or(&e), want, "{line}");
    }
    let short = auto("[auto]\nnight_light = { from = \"23:30\", to = \"23:45\" }").unwrap().night_light.unwrap();
    assert_eq!(short.place, Place::Hours { from: 23 * 60 + 30, to: 23 * 60 + 45 }, "a short night is allowed");
    let both = "[quick]\nnight_light = { toggle = [\"x\"] }\n[auto]\nnight_light = {}";
    assert_eq!(auto(both).unwrap_err(), "auto.night_light and quick.night_light: set one");
    let e = auto("[auto]\nawake_in_fullscreen = true").unwrap_err();
    assert!(e.contains("unknown field `awake_in_fullscreen`"), "{e}");
}

#[test]
fn a_half_configured_shield_does_not_count() {
    let e = auto("[shield]\nflag = \"/run/x\"\n[auto]\nshield = { trusted_wifi = [] }").unwrap_err();
    assert_eq!(e, "auto.shield needs [shield]");
    assert!(auto(&format!("{SHIELD}[auto]\nshield = {{ trusted_wifi = [] }}")).is_ok());
}

#[test]
fn headset_pause_false_is_off() {
    let c = auto("[auto]\nheadset_pause = false").unwrap();
    assert!(!c.headset_pause);
    assert_eq!(c.needs(), Needs::NONE);
}

#[test]
fn needs_follow_the_keys() {
    let none = AutoConfig::default();
    let power = AutoConfig { power_saver: Some(20), ..none.clone() };
    assert_eq!(power.needs(), Needs::BATTERY.or(Needs::POWER_PROFILE));
    let shield = AutoConfig { shield: Some(ShieldAuto { trusted_wifi: vec![] }), ..none.clone() };
    assert_eq!(shield.needs(), Needs::NETWORK);
    let headset = AutoConfig { headset_pause: true, ..none.clone() };
    assert_eq!(headset.needs(), Needs::SOUND.or(Needs::MEDIA));
    let night = AutoConfig { night_light: Some(NightLightConfig { place: Place::Hours { from: 0, to: 1 }, temperature: 4000 }), ..none };
    assert_eq!(night.needs(), Needs::NONE);
}
