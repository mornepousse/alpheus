//! `Raw`, what `bar.toml` holds section by section, and the one place the checks run.
//!
//! `finish` turns a `Raw` into a `BarConfig`, whether the `Raw` was read from the file (`from_table`) or
//! built from the effective configuration with one key changed (`from_config`, `set_key`): the
//! settings of the control center are checked by the very code the file is.
//!
//! Never:
//! - check a change anywhere but in `finish`: a second copy of a bound would drift from the file's;
//! - add a check to `finish` that does not give the same configuration when run twice
//!   (`finish_of_from_config_is_the_identity`): a candidate is a configuration checked once already;
//! - accept a key `set_key` does not list: the table in `alpheus_common::settings::keys` is the
//!   rule, this match is its bar half.

use crate::bar::bar_config::{BarConfig, DEFAULT_HEIGHT, FontConfig};
use crate::bar::module_id::ModuleId;
use crate::commands::actions_config::ActionsConfig;
use crate::commands::auto_config::AutoConfig;
use crate::commands::button_bindings::{ButtonBindings, check_bindings};
use crate::commands::captures_config::{CapturesConfig, check_captures};
use crate::commands::hooks_config::HooksConfig;
use crate::commands::shield_config::{ShieldConfig, check_shield};
use crate::modules::battery_config::BatteryConfig;
use crate::modules::bluetooth_config::BluetoothConfig;
use crate::modules::clock_config::ClockConfig;
use crate::modules::custom_config::{CustomSlotConfig, check_custom};
use crate::modules::failed_config::FailedConfig;
use crate::modules::keyboard_config::KeyboardConfig;
use crate::modules::media_config::{MediaConfig, check_media};
use crate::modules::network_config::NetworkConfig;
use crate::modules::privacy_config::PrivacyConfig;
use crate::modules::resources::{ResourcesConfig, check_resources};
use crate::modules::tray_config::{TrayConfig, tray_icons};
use crate::modules::volume_config::VolumeConfig;
use crate::modules::workspaces_config::WorkspacesConfig;
use crate::notify::notifications_config::{NotificationsConfig, check_notifications};
use crate::notify::osd_config::{OsdConfig, check_osd};
use crate::panels::clipboard_config::ClipboardConfig;
use crate::panels::displays_config::DisplaysConfig;
use crate::panels::quick_config::{PowerConfig, QuickConfig, check_power, check_quick};
use crate::panels::timer_config::{TimerConfig, check_timer};
use alpheus_base::sys::clock;
use alpheus_common::config::toml_errors::{at_line, with_line};
use serde::Deserialize;
use serde::de::IntoDeserializer;
use std::collections::BTreeMap;
use toml::de::DeTable;

/// The section of the voice feature (read aloud, dictation), removed on 2026-12-23
/// (`docs/decisions.md`).
const REMOVED_VOICE: &str = "voice";
/// What a `[voice]` section left in the file is answered: a fixed sentence, not the unknown-field
/// list, so the owner of the file knows the section is to delete and not a typo. The section is
/// dropped and the rest of the file applies: a bar must not lose its settings to a removed feature.
pub(crate) const VOICE_REMOVED: &str = "the voice feature was removed: delete the [voice] section";

/// One value read as `T`, the error reduced to its message.
#[inline(never)]
pub(crate) fn read<'de, T: Deserialize<'de>>(value: impl IntoDeserializer<'de, toml::de::Error>) -> Result<T, String> {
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
    font: FontConfig = FontConfig::default(),
    clock: ClockConfig = ClockConfig::default(),
    workspaces: WorkspacesConfig = WorkspacesConfig::default(),
    actions: ActionsConfig = ActionsConfig::default(),
    resources: ResourcesConfig = ResourcesConfig::default(),
    battery: BatteryConfig = BatteryConfig::default(),
    volume: VolumeConfig = VolumeConfig::default(),
    bluetooth: BluetoothConfig = BluetoothConfig::default(),
    tray: TrayConfig = TrayConfig::default(),
    media: MediaConfig = MediaConfig::default(),
    privacy: PrivacyConfig = PrivacyConfig::default(),
    failed: FailedConfig = FailedConfig::default(),
    notifications: NotificationsConfig = NotificationsConfig::default(),
    osd: OsdConfig = OsdConfig::default(),
    quick: QuickConfig = QuickConfig::default(),
    power: PowerConfig = PowerConfig::default(),
    timer: TimerConfig = TimerConfig::default(),
    keyboard: KeyboardConfig = KeyboardConfig::default(),
    clipboard: ClipboardConfig = ClipboardConfig::default(),
    displays: DisplaysConfig = DisplaysConfig::default(),
    hooks: HooksConfig = HooksConfig::default(),
    shield: ShieldConfig = ShieldConfig::default(),
    captures: CapturesConfig = CapturesConfig::default(),
    auto: AutoConfig = AutoConfig::default(),
    network: NetworkConfig = NetworkConfig::default(),
    custom: Vec<CustomSlotConfig> = Vec::new(),
    bindings: BTreeMap<ModuleId, ButtonBindings> = BTreeMap::default(),
    tooltips: bool = true,
}

/// `n` with the app name of each rule trimmed.
pub(crate) fn with_trimmed_apps(n: &NotificationsConfig) -> NotificationsConfig {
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
            volume: c.volume,
            bluetooth: c.bluetooth,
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
            custom: c.custom.clone(),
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
    check_media(&b.media)?;
    check_notifications(&b.notifications)?;
    check_osd(&b.osd, &modules)?;
    check_dirs(&b)?;
    check_quick(&b.quick)?;
    check_power(&b.power)?;
    check_shield(&b.shield)?;
    check_captures(&b.captures)?;
    check_timer(&b.timer)?;
    check_custom(&b.custom)?;
    check_bindings(&b.bindings, &modules)?;
    Ok(BarConfig {
        height: b.height,
        font: b.font,
        clock: b.clock,
        workspaces: b.workspaces,
        actions: b.actions,
        resources: b.resources,
        battery: b.battery.checked(&modules)?,
        volume: b.volume,
        bluetooth: b.bluetooth,
        modules,
        auto: b.auto.checked(&b.shield, &b.quick)?,
        network: b.network,
        custom: b.custom,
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

fn check_no_duplicate_modules(modules: &[ModuleId]) -> Result<(), String> {
    for (i, m) in modules.iter().enumerate() {
        if modules[..i].contains(m) {
            return Err(format!("duplicate module \"{}\"", m.name()));
        }
    }
    Ok(())
}

fn check_bar_basics(b: &Raw) -> Result<(), String> {
    if !(12..=64).contains(&b.height) {
        return Err(format!("height {} out of range 12 to 64 px", b.height));
    }
    b.font.check()?;
    if b.clock.format.trim().is_empty() {
        return Err("clock.format empty".into());
    }
    clock::validate(&b.clock.format).map_err(|m| format!("clock.format: {m}"))?;
    clock::validate(&b.clock.date).map_err(|m| format!("clock.date: {m}"))?;
    crate::modules::clock_config::check_zones(&b.clock.zones)?;
    crate::modules::clock_config::check_calendars(&b.clock.calendars)?;
    Ok(())
}

fn check_dirs(b: &Raw) -> Result<(), String> {
    if !b.privacy.dev_dir.is_absolute() {
        return Err("privacy.dev_dir must be an absolute path".into());
    }
    if !b.privacy.proc_dir.is_absolute() {
        return Err("privacy.proc_dir must be an absolute path".into());
    }
    if !b.displays.drm_dir.is_absolute() {
        return Err("displays.drm_dir must be an absolute path".into());
    }
    Ok(())
}
