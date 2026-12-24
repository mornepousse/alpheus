use crate::bar::bar_config::BarConfig;
use crate::bar::errors::unquoted;
use crate::bar::keys::{get_key, set_key};
use crate::bar::raw::{Raw, finish};
use alpheus_common::settings::keys::KEYS;
use alpheus_common::settings::keys::file::File;

/// `bar.toml` text of one key: `height = 20`, or `[font]` then `size = 20`.
fn one_key_file(path: &str, value: &toml::Value) -> String {
    match path.rsplit_once('.') {
        None => format!("{path} = {value}\n"),
        Some((table, key)) => format!("[{table}]\n{key} = {value}\n"),
    }
}

fn full_text() -> String {
    r#"
modules = ["workspaces", "battery", "notifications", "osd", "clock", "tray", "resources"]
height = 26

[font]
family = "Example Sans"
size = 13.5
fallback = ["Example Mono"]

[clock]
date = ""
week_numbers = true

[resources]
show = ["cpu", "memory"]
disk_mounts = ["/", "/data"]

[battery]
warn = [5, 20, 10, 20]
charge_limit = true

[tray.icons]
"Example Chat" = "x"

[notifications]
timeout = 8
history = 40

[[notifications.rules]]
app = "  Fictional Chat "
action = "mute"

[[notifications.rules]]
app = "Example Mail"
urgency = "low"

[osd]
kinds = ["volume", "dnd"]

[shield]
flag = "/var/lib/test-shield/on"
on = ["pkexec", "/x/helper", "on"]
off = ["pkexec", "/x/helper", "off"]
allow = ["pkexec", "/x/helper", "allow", "{id}"]

[auto]
power_saver = 15
headset_pause = true
night_light = { from = "22:00", to = "06:30", temperature = 3800 }

[auto.shield]
trusted_wifi = ["home-5g", "cafe-guest"]

[network]
"#
    .to_string()
}

/// A candidate is the effective configuration checked once more: a check that rewrote its input
/// (sorted, trimmed, lower-cased) must give the same configuration the second time, or every set
/// would drift the settings it did not touch.
#[test]
fn finish_of_from_config_is_the_identity() {
    for text in ["".to_string(), full_text()] {
        let c = BarConfig::from_text(&text).unwrap_or_else(|e| panic!("fixture: {e}"));
        assert_eq!(finish(Raw::from_config(&c)), Ok(c.clone()), "{text}");
    }
    let full = BarConfig::from_text(&full_text()).unwrap();
    assert!(full.shield.configured() && full.auto.shield.is_some() && !full.notifications.rules.is_empty());
    assert_eq!(full.battery.warn, [20, 10, 5], "the check ran once already");
    assert_eq!(full.notifications.rules[0].app, "Fictional Chat");
}

#[test]
fn set_key_has_the_files_words() {
    use toml::Value::{Float, Integer};
    let cases: Vec<(&str, Vec<toml::Value>)> = vec![
        ("height", [11, 12, 64, 65].map(Integer).to_vec()),
        ("font.size", [5.0, 6.0, 48.0, 49.0].map(Float).to_vec()),
        ("notifications.timeout", [1, 2, 20, 21].map(Integer).to_vec()),
        ("osd.timeout_ms", [599, 600, 5000, 5001].map(Integer).to_vec()),
        ("height", vec![toml::Value::String("tall".into())]),
    ];
    for (path, values) in cases {
        for value in values {
            // The file's refusal also names its line and hides the value (`config::at_line`); the
            // words are the same.
            let via_file = BarConfig::from_text(&one_key_file(path, &value)).map_err(|e| e.trim_end_matches(", line 1").to_string());
            let mut raw = Raw::from_config(&BarConfig::default());
            let via_set = set_key(&mut raw, path, value.clone()).and_then(|()| finish(raw)).map_err(|e| unquoted(&e));
            assert_eq!(via_set, via_file, "{path} = {value}");
        }
    }
}

#[test]
fn cross_key_checks_refuse_a_candidate() {
    use toml::Value::{Array, Integer, String as Str};
    let set = |base: &str, path: &str, value: toml::Value| {
        let mut raw = Raw::from_config(&BarConfig::from_text(base).unwrap());
        set_key(&mut raw, path, value).and_then(|()| finish(raw)).map(|_| ())
    };
    let err = set("", "notifications.timeout_min", Integer(10)).unwrap_err();
    assert!(err.starts_with("notifications: need 1"), "{err}");
    let night: toml::Value = toml::from_str("from = \"22:00\"\nto = \"06:00\"").unwrap();
    let err = set("[quick.night_light]\ntoggle = [\"example-toggle\"]\n", "auto.night_light", night.clone()).unwrap_err();
    assert!(err.contains("quick.night_light"), "{err}");
    assert!(set("", "auto.night_light", night).is_ok());
    let err = set("modules = [\"osd\", \"clock\"]\n", "osd.kinds", Array(vec![Str("dnd".into())])).unwrap_err();
    assert!(err.contains("needs \"notifications\""), "{err}");
    let err = set("", "auto.shield.trusted_wifi", Array(vec![Str("home-5g".into())])).unwrap_err();
    assert!(err.contains("auto.shield needs [shield]"), "{err}");
}

#[test]
fn get_key_covers_every_bar_path_of_the_table() {
    let c = BarConfig::default();
    for k in KEYS.iter().filter(|k| k.file == File::Bar) {
        assert!(get_key(&c, k.path).is_some(), "{}", k.path);
    }
    assert_eq!(get_key(&c, "height"), Some(toml::Value::Integer(22)));
    assert_eq!(get_key(&c, "clock.format"), Some(toml::Value::String("%H:%M".into())));
    assert_eq!(get_key(&c, "launcher.rows"), None, "not a bar key");
}

/// What a row shows is what the key accepts back: set the value read, nothing changes.
#[test]
fn what_get_key_shows_set_key_takes_back() {
    for text in ["".to_string(), full_text()] {
        let c = BarConfig::from_text(&text).unwrap();
        for k in KEYS.iter().filter(|k| k.file == File::Bar) {
            let mut raw = Raw::from_config(&c);
            set_key(&mut raw, k.path, get_key(&c, k.path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", k.path));
            assert_eq!(finish(raw).as_ref(), Ok(&c), "{}", k.path);
        }
    }
}

#[test]
fn an_unlisted_key_is_refused() {
    let mut raw = Raw::from_config(&BarConfig::default());
    assert!(set_key(&mut raw, "workspaces.command", toml::Value::Array(vec![])).is_err());
    assert!(set_key(&mut raw, "launcher.rows", toml::Value::Integer(5)).is_err());
}
