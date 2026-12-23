//! The keys of `bar.toml` the control center reads and sets: `get_key` and `set_key`.

use crate::bar::bar_config::BarConfig;
use crate::bar::raw::{Raw, read};
use crate::commands::night_light_config::NightLightConfig;
use crate::commands::place::Place;
use crate::commands::shield_auto::ShieldAuto;
use crate::notify::notify_rule::NotifyRule;
use crate::notify::rule_action::RuleAction;
use crate::notify::rule_urgency::RuleUrgency;
use std::path::PathBuf;

/// A value as the wire and the center show it: one TOML value.
trait Shown {
    fn shown(&self) -> toml::Value;
}

macro_rules! shown_int {
    ($($ty:ty),*) => {$(impl Shown for $ty {
        fn shown(&self) -> toml::Value { toml::Value::Integer(i64::from(*self)) }
    })*};
}
shown_int!(u8, u16, u32);

impl Shown for f32 {
    fn shown(&self) -> toml::Value {
        toml::Value::Float(f64::from(*self))
    }
}

impl Shown for bool {
    fn shown(&self) -> toml::Value {
        toml::Value::Boolean(*self)
    }
}

impl Shown for String {
    fn shown(&self) -> toml::Value {
        toml::Value::String(self.clone())
    }
}

impl Shown for Vec<String> {
    fn shown(&self) -> toml::Value {
        words(self.iter().map(String::as_str))
    }
}

impl Shown for Vec<PathBuf> {
    fn shown(&self) -> toml::Value {
        words(self.iter().map(|p| p.to_str().unwrap_or_default()))
    }
}

fn words<'a>(items: impl Iterator<Item = &'a str>) -> toml::Value {
    toml::Value::Array(items.map(|s| toml::Value::String(s.to_string())).collect())
}

fn rule_value(r: &NotifyRule) -> toml::Value {
    let mut t = toml::Table::new();
    t.insert("app".into(), r.app.clone().into());
    match r.action {
        Some(RuleAction::Mute) => t.insert("action".into(), "mute".into()),
        Some(RuleAction::Drop) => t.insert("action".into(), "drop".into()),
        None => None,
    };
    match r.urgency {
        Some(RuleUrgency::Low) => t.insert("urgency".into(), "low".into()),
        Some(RuleUrgency::Normal) => t.insert("urgency".into(), "normal".into()),
        Some(RuleUrgency::Critical) => t.insert("urgency".into(), "critical".into()),
        None => None,
    };
    toml::Value::Table(t)
}

/// `auto.night_light` as a row shows it: `false` when off, else the table the file would hold.
fn night_light_value(n: Option<&NightLightConfig>) -> toml::Value {
    let Some(n) = n else { return false.into() };
    let mut t = toml::Table::new();
    let hhmm = |m: u16| format!("{:02}:{:02}", m / 60, m % 60);
    match n.place {
        Place::Sun { latitude, longitude } => {
            t.insert("latitude".into(), latitude.into());
            t.insert("longitude".into(), longitude.into());
        }
        Place::Hours { from, to } => {
            t.insert("from".into(), hhmm(from).into());
            t.insert("to".into(), hhmm(to).into());
        }
    }
    t.insert("temperature".into(), i64::from(n.temperature).into());
    toml::Value::Table(t)
}

/// `auto.night_light`: `false` is off, a table is the file's own.
fn set_night_light(raw: &mut Raw, v: toml::Value) -> Result<(), String> {
    raw.auto.night_light = match v {
        toml::Value::Boolean(false) => None,
        v => Some(read(v)?),
    };
    Ok(())
}

/// `battery.charge_limit` is the chooser's `on`/`off` as a row shows it (`""`: left alone, which sets it back to unset); a
/// bool, the file's own form, is taken too.
fn set_charge_limit(raw: &mut Raw, v: toml::Value) -> Result<(), String> {
    raw.battery.charge_limit = match v.as_str() {
        Some("") => None,
        Some("on") => Some(true),
        Some("off") => Some(false),
        _ => Some(read(v)?),
    };
    Ok(())
}

/// `auto.shield.trusted_wifi`: an empty list is no automatic Shield at all (`auto.shield` unset),
/// as the row cannot tell the two apart; Shield on a Wi-Fi with nothing trusted stays file-only.
fn set_trusted_wifi(raw: &mut Raw, v: toml::Value) -> Result<(), String> {
    let trusted_wifi: Vec<String> = read(v)?;
    raw.auto.shield = (!trusted_wifi.is_empty()).then_some(ShieldAuto { trusted_wifi });
    Ok(())
}

/// `auto.power_saver` is a slider that reads off at 0.
fn set_power_saver(raw: &mut Raw, v: toml::Value) -> Result<(), String> {
    let percent: u8 = read(v)?;
    raw.auto.power_saver = (percent != 0).then_some(percent);
    Ok(())
}

/// The keys the control center can set in `bar.toml`, each read (`get_key`: the value a row shows)
/// and written (`set_key`: the value a change brings, read as the file reads it). One list for both,
/// so a key cannot be settable and unreadable. `plain` keys are one field, `special` ones say how.
macro_rules! bar_keys {
    ($c:ident, $r:ident, $v:ident;
     plain { $($path:literal => $($f:ident).+),* $(,)? }
     special { $($spath:literal => ($get:expr, $set:expr)),* $(,)? }) => {
        /// The value the key has in `c`, in the widget's own words; None for a key that is not a bar key.
        pub fn get_key($c: &BarConfig, path: &str) -> Option<toml::Value> {
            Some(match path {
                $($path => $c.$($f).+.shown(),)*
                $($spath => $get,)*
                _ => return None,
            })
        }

        /// Puts `value` in the key's place of the candidate, read as the file reads it; the checks
        /// are `finish`'s.
        pub fn set_key($r: &mut Raw, path: &str, $v: toml::Value) -> Result<(), String> {
            match path {
                $($path => $r.$($f).+ = read($v)?,)*
                $($spath => $set?,)*
                _ => return Err("not a setting".into()),
            }
            Ok(())
        }
    };
}

bar_keys! { c, r, v;
    plain {
        "height" => height,
        "font.family" => font.family,
        "font.size" => font.size,
        "font.fallback" => font.fallback,
        "clock.format" => clock.format,
        "clock.date" => clock.date,
        "clock.calendar" => clock.calendar,
        "clock.week_numbers" => clock.week_numbers,
        "resources.disk_mounts" => resources.disk_mounts,
        "notifications.timeout" => notifications.timeout,
        "notifications.timeout_min" => notifications.timeout_min,
        "notifications.timeout_max" => notifications.timeout_max,
        "notifications.max_visible" => notifications.max_visible,
        "notifications.width" => notifications.width,
        "notifications.history" => notifications.history,
        "notifications.dnd_while_sharing" => notifications.dnd_while_sharing,
        "failed.notify" => failed.notify,
        "osd.timeout_ms" => osd.timeout_ms,
        "auto.headset_pause" => auto.headset_pause,
        "displays.auto" => displays.auto,
        "clipboard.enabled" => clipboard.enabled,
        "timer.work" => timer.work,
        "timer.short_break" => timer.short_break,
        "timer.long_break" => timer.long_break,
        "timer.rounds" => timer.rounds,
    }
    special {
        "modules" => (words(c.modules.iter().map(|m| m.name())), Ok::<_, String>(r.modules = Some(read(v)?))),
        "resources.show" => (words(c.resources.show.iter().map(|i| i.name())), Ok::<_, String>(r.resources.show = read(v)?)),
        "notifications.rules" => (
            toml::Value::Array(c.notifications.rules.iter().map(rule_value).collect()),
            Ok::<_, String>(r.notifications.rules = read(v)?)
        ),
        "osd.kinds" => (words(c.osd.kinds.iter().map(|k| k.name())), Ok::<_, String>(r.osd.kinds = read(v)?)),
        "auto.night_light" => (night_light_value(c.auto.night_light.as_ref()), set_night_light(r, v)),
        "auto.power_saver" => (i64::from(c.auto.power_saver.unwrap_or(0)).into(), set_power_saver(r, v)),
        "auto.shield.trusted_wifi" => (
            c.auto.shield.as_ref().map_or_else(|| words(std::iter::empty()), |s| s.trusted_wifi.shown()),
            set_trusted_wifi(r, v)
        ),
        "battery.charge_limit" => (
            match c.battery.charge_limit {
                Some(true) => "on".into(),
                Some(false) => "off".into(),
                None => "".into(),
            },
            set_charge_limit(r, v)
        ),
    }
}
