//! What `bar.toml` holds, section by section (`Raw`), and the one place the checks run: `finish`
//! turns a `Raw` into a `BarConfig`, whether the `Raw` was read from the file (`from_table`) or
//! built from the effective configuration with one key changed (`from_config`, `set_key`): the
//! settings of the control center are checked by the very code the file is.
//!
//! Never:
//! - check a change anywhere but in `finish`: a second copy of a bound would drift from the file's;
//! - add a check to `finish` that does not give the same configuration when run twice
//!   (`finish_of_from_config_is_the_identity`): a candidate is a configuration checked once already;
//! - accept a key `set_key` does not list: the table in `alpheus_common::settings::keys` is the
//!   rule, this match is its bar half.

use super::*;

/// The section of the voice feature (read aloud, dictation), removed on 2026-12-23
/// (`docs/decisions.md`).
const REMOVED_VOICE: &str = "voice";
/// What a `[voice]` section left in the file is answered: a fixed sentence, not the unknown-field
/// list, so the owner of the file knows the section is to delete and not a typo. The section is
/// dropped and the rest of the file applies: a bar must not lose its settings to a removed feature.
pub(super) const VOICE_REMOVED: &str = "the voice feature was removed: delete the [voice] section";

/// One value read as `T`, the error reduced to its message.
#[inline(never)]
pub(super) fn read<'de, T: Deserialize<'de>>(value: impl IntoDeserializer<'de, toml::de::Error>) -> Result<T, String> {
    T::deserialize(value.into_deserializer()).map_err(|e| e.message().to_string())
}

/// One section of the file read as `T`, its error with the line it is on (the error's own span, else
/// the section's) and its quoted values hidden (`with_line`).
#[inline(never)]
fn read_at<'de, T: Deserialize<'de>>(text: &str, value: toml::Spanned<toml::de::DeValue<'de>>) -> Result<T, String> {
    let start = value.span().start;
    T::deserialize(value.into_deserializer()).map_err(|e| at_line(text, e.span().map_or(start, |s| s.start), e.message()))
}

/// What `bar.toml` holds, read one section at a time (`Raw::from_table`): each section is its own
/// `Deserialize` call (`read`), so the compiler keeps one visitor per section instead of folding them
/// into a single one for the whole file. The words of an error are the derive's: same messages, and the
/// first in the keys' alphabetical order (the table is a sorted map).
macro_rules! raw {
    ($($key:ident: $ty:ty = $default:expr,)*) => {
        pub struct Raw { $(pub(super) $key: $ty,)* }

        impl Raw {
            /// The sections of the file, and what a dropped `[voice]` is answered (`VOICE_REMOVED`
            /// with its line): that section alone is not an error of the file.
            pub(super) fn from_table(text: &str) -> Result<(Raw, Option<String>), String> {
                let table = DeTable::parse(text).map_err(|e| with_line(text, &e))?.into_inner();
                let mut raw = Raw { $($key: $default,)* };
                let mut removed = None;
                for (key, value) in table {
                    match &**key.get_ref() {
                        $(stringify!($key) => raw.$key = read_at(text, value)?,)*
                        REMOVED_VOICE => removed = Some(at_line(text, key.span().start, VOICE_REMOVED)),
                        _ => {
                            const KEYS: &[&str] = &[$(stringify!($key)),*];
                            let e = <toml::de::Error as serde::de::Error>::unknown_field(key.get_ref(), KEYS);
                            return Err(at_line(text, key.span().start, e.message()));
                        }
                    }
                }
                Ok((raw, removed))
            }
        }
    };
}

raw! {
    modules: Option<Vec<ModuleId>> = None,
    height: u32 = DEFAULT_HEIGHT,
    font: FontConfig = Default::default(),
    clock: ClockConfig = Default::default(),
    workspaces: WorkspacesConfig = Default::default(),
    actions: ActionsConfig = Default::default(),
    resources: ResourcesConfig = Default::default(),
    battery: BatteryConfig = Default::default(),
    tray: TrayConfig = Default::default(),
    media: MediaConfig = Default::default(),
    privacy: PrivacyConfig = Default::default(),
    failed: FailedConfig = Default::default(),
    notifications: NotificationsConfig = Default::default(),
    osd: OsdConfig = Default::default(),
    quick: QuickConfig = Default::default(),
    power: PowerConfig = Default::default(),
    timer: TimerConfig = Default::default(),
    keyboard: KeyboardConfig = Default::default(),
    clipboard: ClipboardConfig = Default::default(),
    displays: DisplaysConfig = Default::default(),
    hooks: HooksConfig = Default::default(),
    shield: ShieldConfig = Default::default(),
    captures: CapturesConfig = Default::default(),
    auto: AutoConfig = Default::default(),
    network: NetworkConfig = Default::default(),
    bindings: BTreeMap<ModuleId, ButtonBindings> = Default::default(),
    tooltips: bool = true,
}

/// `n` with the app name of each rule trimmed.
pub(super) fn with_trimmed_apps(n: &NotificationsConfig) -> NotificationsConfig {
    let mut n = n.clone();
    for r in &mut n.rules {
        r.app = r.app.trim().to_string();
    }
    n
}

impl Raw {
    /// The raw sections of a configuration already checked once: the candidate a change starts from.
    pub fn from_config(c: &BarConfig) -> Raw {
        Raw {
            modules: Some(c.modules.clone()),
            height: c.height,
            font: c.font.clone(),
            clock: c.clock.clone(),
            workspaces: c.workspaces.clone(),
            actions: c.actions.clone(),
            resources: c.resources.clone(),
            battery: c.battery.clone(),
            tray: c.tray.clone(),
            media: c.media.clone(),
            privacy: c.privacy.clone(),
            failed: c.failed.clone(),
            notifications: c.notifications.clone(),
            osd: c.osd.clone(),
            quick: c.quick.clone(),
            power: c.power.clone(),
            timer: c.timer.clone(),
            keyboard: c.keyboard.clone(),
            clipboard: c.clipboard.clone(),
            displays: c.displays.clone(),
            hooks: c.hooks.clone(),
            shield: c.shield.clone(),
            captures: c.captures.clone(),
            auto: c.auto.clone(),
            network: c.network.clone(),
            bindings: c.bindings.clone(),
            tooltips: c.tooltips,
        }
    }
}

/// Every check of `bar.toml`, then the configuration they allow.
pub fn finish(mut b: Raw) -> Result<BarConfig, String> {
    let modules = b.modules.take().unwrap_or_else(ModuleId::defaults);
    check_no_duplicate_modules(&modules)?;
    check_bar_basics(&b)?;
    check_resources(&b.resources)?;
    check_commands(&b.actions)?;
    check_media(&b.media)?;
    check_notifications(&b.notifications)?;
    check_osd(&b.osd, &modules)?;
    check_dirs(&b)?;
    check_quick(&b.quick)?;
    check_power(&b.power)?;
    check_hooks(&b.hooks)?;
    check_shield(&b.shield)?;
    check_captures(&b.captures)?;
    check_timer(&b.timer)?;
    check_bindings(&b.bindings, &modules)?;
    Ok(BarConfig {
        height: b.height,
        font: b.font,
        clock: b.clock,
        workspaces: b.workspaces,
        actions: b.actions,
        resources: b.resources,
        battery: b.battery.checked(&modules)?,
        modules,
        auto: b.auto.checked(&b.shield, &b.quick)?,
        network: check_network(b.network)?,
        tray: TrayConfig { icons: tray_icons(b.tray.icons)?, ..b.tray },
        media: b.media,
        privacy: b.privacy,
        failed: b.failed,
        notifications: with_trimmed_apps(&b.notifications),
        osd: b.osd,
        quick: b.quick,
        power: b.power,
        timer: b.timer,
        keyboard: b.keyboard,
        clipboard: b.clipboard,
        displays: b.displays,
        hooks: b.hooks,
        shield: b.shield,
        captures: b.captures,
        bindings: b.bindings,
        tooltips: b.tooltips,
        notes: Vec::new(),
    })
}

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

#[cfg(test)]
mod tests;
