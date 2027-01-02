//! `BarConfig`, what `bar.toml` gives once read and checked.

use crate::bar::errors::KEPT;
use crate::bar::module_id::ModuleId;
use crate::bar::raw::{Raw, finish};
use crate::commands::actions_config::ActionsConfig;
use crate::commands::auto_config::AutoConfig;
use crate::commands::button_bindings::ButtonBindings;
use crate::commands::captures_config::CapturesConfig;
use crate::commands::hooks_config::HooksConfig;
use crate::commands::shield_config::ShieldConfig;
use crate::modules::battery_config::BatteryConfig;
use crate::modules::bluetooth_config::BluetoothConfig;
use crate::modules::clock_config::ClockConfig;
use crate::modules::custom_config::CustomSlotConfig;
use crate::modules::failed_config::FailedConfig;
use crate::modules::keyboard_config::KeyboardConfig;
use crate::modules::media_config::MediaConfig;
use crate::modules::network_config::NetworkConfig;
use crate::modules::privacy_config::PrivacyConfig;
use crate::modules::resources::ResourcesConfig;
use crate::modules::tray_config::TrayConfig;
use crate::modules::volume_config::VolumeConfig;
use crate::modules::workspaces_config::WorkspacesConfig;
use crate::notify::notifications_config::NotificationsConfig;
use crate::notify::osd_config::OsdConfig;
use crate::panels::clipboard_config::ClipboardConfig;
use crate::panels::displays_config::DisplaysConfig;
use crate::panels::quick_config::{PowerConfig, QuickConfig};
use crate::panels::timer_config::TimerConfig;
pub use alpheus_common::config::font::FontConfig;
use std::collections::BTreeMap;
use std::path::Path;

pub const DEFAULT_HEIGHT: u32 = 22;

#[derive(Debug, Clone, PartialEq)]
pub struct BarConfig {
    pub modules: Vec<ModuleId>,
    /// Height of the bar, in logical px.
    pub height: u32,
    pub font: FontConfig,
    pub clock: ClockConfig,
    pub workspaces: WorkspacesConfig,
    pub actions: ActionsConfig,
    pub resources: ResourcesConfig,
    pub battery: BatteryConfig,
    pub volume: VolumeConfig,
    pub bluetooth: BluetoothConfig,
    pub tray: TrayConfig,
    pub media: MediaConfig,
    pub privacy: PrivacyConfig,
    pub failed: FailedConfig,
    pub notifications: NotificationsConfig,
    pub osd: OsdConfig,
    pub quick: QuickConfig,
    pub power: PowerConfig,
    pub timer: TimerConfig,
    pub keyboard: KeyboardConfig,
    pub clipboard: ClipboardConfig,
    pub displays: DisplaysConfig,
    pub hooks: HooksConfig,
    pub shield: ShieldConfig,
    pub captures: CapturesConfig,
    pub auto: AutoConfig,
    pub network: NetworkConfig,
    /// `[[custom]]`: push-driven custom slots (at most 8, empty by default).
    pub custom: Vec<CustomSlotConfig>,
    /// `[bindings.<module>]`: the buttons bound to a command or a verb; empty: today's clicks.
    pub bindings: BTreeMap<ModuleId, ButtonBindings>,
    /// The hover tooltips of the modules and the tray; false: no hover timer at all.
    pub tooltips: bool,
    /// One line per retired key the file still holds (`retired::RETIRED_KEYS`), for the start's log.
    pub notes: Vec<String>,
}

impl Default for BarConfig {
    fn default() -> Self {
        BarConfig {
            modules: ModuleId::defaults(),
            height: DEFAULT_HEIGHT,
            font: FontConfig::default(),
            clock: ClockConfig::default(),
            workspaces: WorkspacesConfig::default(),
            actions: ActionsConfig::default(),
            resources: ResourcesConfig::default(),
            battery: BatteryConfig::default(),
            volume: VolumeConfig::default(),
            bluetooth: BluetoothConfig::default(),
            tray: TrayConfig::default(),
            media: MediaConfig::default(),
            privacy: PrivacyConfig::default(),
            failed: FailedConfig::default(),
            notifications: NotificationsConfig::default(),
            osd: OsdConfig::default(),
            quick: QuickConfig::default(),
            power: PowerConfig::default(),
            timer: TimerConfig::default(),
            keyboard: KeyboardConfig::default(),
            clipboard: ClipboardConfig::default(),
            displays: DisplaysConfig::default(),
            hooks: HooksConfig::default(),
            shield: ShieldConfig::default(),
            captures: CapturesConfig::default(),
            auto: AutoConfig::default(),
            network: NetworkConfig::default(),
            custom: Vec::new(),
            bindings: BTreeMap::new(),
            tooltips: true,
            notes: Vec::new(),
        }
    }
}

impl BarConfig {
    /// Absent → defaults with no message; unreadable or invalid → defaults + message; a `[voice]`
    /// section left in a valid file → the file without it + a message that starts with `KEPT`.
    pub fn load(path: &Path) -> (BarConfig, Option<String>) {
        match alpheus_common::files::read::read_bounded(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (BarConfig::default(), None),
            Err(e) => (BarConfig::default(), Some(format!("bar.toml unreadable: {}", alpheus_base::log::kind_word(e.kind())))),
            Ok(s) => match Self::read(&s) {
                Ok((c, removed)) => (c, removed.map(|m| format!("{KEPT}{m}"))),
                Err(m) => (BarConfig::default(), Some(format!("bar.toml invalid: {m}"))),
            },
        }
    }

    /// The file's configuration; a `[voice]` section left in it is dropped without a word (`read`
    /// says it).
    pub fn from_text(s: &str) -> Result<BarConfig, String> {
        Self::read(s).map(|(c, _)| c)
    }

    /// The file's configuration, and what a dropped `[voice]` section is answered: the one error
    /// that does not cost the file its other sections.
    pub fn read(s: &str) -> Result<(BarConfig, Option<String>), String> {
        let (mut raw, removed) = Raw::from_table(s)?;
        raw.modules = raw.modules.map(with_split_modules);
        Ok((finish(raw)?, removed))
    }
}

/// A hand-written list from before `vpn` and `peripherals` left `network` and `battery`: each is
/// put right after its parent, so nothing goes from the bar on upgrade. Only `bar.toml`'s list: one
/// saved from the control center holds what was ticked there.
pub(crate) fn with_split_modules(mut modules: Vec<ModuleId>) -> Vec<ModuleId> {
    for (parent, part) in [(ModuleId::Network, ModuleId::Vpn), (ModuleId::Battery, ModuleId::Peripherals)] {
        if !modules.contains(&part)
            && let Some(at) = modules.iter().position(|m| *m == parent)
        {
            modules.insert(at + 1, part);
        }
    }
    modules
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::temp_path::{TempPath, mkfifo, promptly};

    #[test]
    fn a_fifo_named_bar_toml_is_unreadable_and_does_not_block() {
        let dir = TempPath::dir("bar-toml-fifo");
        let path = dir.join("bar.toml");
        mkfifo(&path);
        let (config, message) = promptly(move || BarConfig::load(&path));
        assert_eq!(config, BarConfig::default());
        assert_eq!(message.as_deref(), Some("bar.toml unreadable: invalid"));
    }

    #[test]
    fn a_bar_toml_over_the_cap_is_unreadable() {
        let dir = TempPath::dir("bar-toml-big");
        let path = dir.join("bar.toml");
        std::fs::write(&path, format!("#{}\n", "x".repeat(2 << 20))).unwrap();
        assert_eq!(BarConfig::load(&path).1.as_deref(), Some("bar.toml unreadable: io"));
    }
}
