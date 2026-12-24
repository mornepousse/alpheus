//! `HookId`, the thirteen events a hook may be set on: its key, what it reads, what it needs.

use crate::features::hooks::COUNT;
use alpheus_bar::state::modules::needs::needs_of;
use alpheus_config::bar::needs::Needs;
use alpheus_config::{bar::module_id::ModuleId, notify::osd_config::OsdConfig};

/// The events a hook can be set on. Each one is a key of `[hooks]` (`HookId::key`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookId {
    Started,
    ThemeMode,
    Dnd,
    BatteryCharge,
    BatteryLevel,
    PowerProfile,
    Network,
    Vpn,
    Bluetooth,
    Privacy,
    Displays,
    Shield,
    FailedUnits,
}

impl HookId {
    /// Every event, in the order of `HooksConfig::commands` (a test checks it).
    pub const ALL: [HookId; COUNT] = [
        HookId::Started,
        HookId::ThemeMode,
        HookId::Dnd,
        HookId::BatteryCharge,
        HookId::BatteryLevel,
        HookId::PowerProfile,
        HookId::Network,
        HookId::Vpn,
        HookId::Bluetooth,
        HookId::Privacy,
        HookId::Displays,
        HookId::Shield,
        HookId::FailedUnits,
    ];

    /// The `[hooks]` key.
    pub fn key(self) -> &'static str {
        match self {
            HookId::Started => "started",
            HookId::ThemeMode => "theme_mode",
            HookId::Dnd => "dnd",
            HookId::BatteryCharge => "battery_charge",
            HookId::BatteryLevel => "battery_level",
            HookId::PowerProfile => "power_profile",
            HookId::Network => "network",
            HookId::Vpn => "vpn",
            HookId::Bluetooth => "bluetooth",
            HookId::Privacy => "privacy",
            HookId::Displays => "displays",
            HookId::Shield => "shield",
            HookId::FailedUnits => "failed_units",
        }
    }

    /// Whether the configured `modules`, the OSD's kinds (`osd`) or `[shield]` read what this event
    /// comes from. A hook never adds a source: an event nothing reads never fires. See
    /// docs/decisions.md, "A hook never adds a source".
    pub fn reads(self, modules: &[ModuleId], osd: &OsdConfig, shield_configured: bool) -> bool {
        // A closure that captures `modules` and `osd`: `needs_of` works out what the modules and the
        // OSD's kinds read.
        let needs = || needs_of(modules, osd);
        match self {
            HookId::Started | HookId::ThemeMode => true,
            HookId::Dnd => modules.contains(&ModuleId::Notifications),
            HookId::BatteryCharge | HookId::BatteryLevel => needs().contains(Needs::BATTERY),
            HookId::PowerProfile => needs().contains(Needs::POWER_PROFILE),
            HookId::Network | HookId::Vpn => needs().contains(Needs::NETWORK),
            HookId::Bluetooth => needs().contains(Needs::BLUETOOTH),
            HookId::Privacy => modules.contains(&ModuleId::Privacy),
            HookId::Displays => modules.contains(&ModuleId::Displays),
            // The flag is watched by `ShieldApp`, which exists with a configured `[shield]` alone.
            HookId::Shield => shield_configured,
            HookId::FailedUnits => needs().contains(Needs::UNITS),
        }
    }

    /// What the log says is missing when `reads` is false.
    pub fn needs(self) -> &'static str {
        match self {
            HookId::Started | HookId::ThemeMode => "",
            // Every path to `dnd_apply` needs the module: the bell, the quick panel's row (shown only
            // with it), the verb and `dnd_while_sharing`.
            HookId::Dnd => "notifications",
            HookId::BatteryCharge | HookId::BatteryLevel => "battery",
            HookId::PowerProfile => "quick",
            HookId::Network | HookId::Vpn => "network or quick",
            HookId::Bluetooth => "bluetooth or quick",
            HookId::Privacy => "privacy",
            HookId::Displays => "displays",
            HookId::Shield => "[shield]",
            HookId::FailedUnits => "failed",
        }
    }

    /// The event's place in `ALL`, which is also its place in the arrays of `Hooks`.
    pub(super) fn index(self) -> usize {
        self as usize
    }
}
