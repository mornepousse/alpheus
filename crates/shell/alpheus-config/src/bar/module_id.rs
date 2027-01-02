//! The bar's modules: the name `modules` spells, and the few facts the checks of `[bindings]` read.

use serde::Deserialize;

/// The bar's modules: `[bar] modules` both orders the bar (`ModuleId::defaults` without it) and
/// says which daemon features run at all, so the OSD, the quick panel and the screens are named
/// here although they draw no segment. An unknown name is an error when the file is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModuleId {
    /// The launcher's button (opens the launcher on a left click).
    Launcher,
    Workspaces,
    Window,
    /// The keyboard layout and the compositor's bind mode, display only. Opt-in: not in the
    /// default `modules` (`ModuleId::defaults`).
    Keyboard,
    Media,
    /// The privacy indicators: who holds the microphone, the camera or the screen.
    Privacy,
    /// Shield mode: a green glyph drawn only while the mode is on; its row and
    /// detail live in the quick panel.
    Shield,
    /// The failed-units count: `󰀦 N` when a unit of the system or the user
    /// manager is in the failed state; nothing at 0. A left click opens the control center's Diagnostics tab.
    Failed,
    Volume,
    Network,
    /// The VPN indicator: drawn only while a VPN is up, in the signal colour.
    Vpn,
    Bluetooth,
    /// The laptop's own battery.
    Battery,
    /// The batteries of the devices: mouse, headset, controller (`[battery] peripherals`).
    Peripherals,
    Resources,
    Tray,
    Notifications,
    /// The on-screen display: volume, microphone and brightness in a pill at the bottom
    /// of the focused output. No segment in the bar.
    Osd,
    /// The quick settings panel: opened by a left click on the volume, network or
    /// Bluetooth module, or `alpheus-launch --quick`. No segment in the bar.
    Quick,
    /// The screens: read and changed through the output management protocol, the
    /// matching profile applied on hotplug. No segment in the bar.
    Displays,
    /// Push-driven custom slots (`[[custom]]` + `alpheus-launch --custom <id>`). Opt-in: not in
    /// the default `modules` (`ModuleId::defaults`).
    Custom,
    /// The focus timer: a chip with a countdown, a Pomodoro or a stopwatch, a popup
    /// under it and `alpheus-launch --timer`. One dim glyph at rest unless `[timer] idle = "hidden"`.
    Timer,
    Clock,
    /// The power button: ⏻ at the bar's end, a left click opens its menu with
    /// `[quick]`'s lock, logout, reboot and poweroff. No segment when all four are empty.
    Power,
}

impl ModuleId {
    /// Every module, in declaration order; `modules::table::MODULES` has one row each in this order,
    /// which `modules::tests` pins.
    pub const ALL: [ModuleId; 24] = [
        ModuleId::Launcher,
        ModuleId::Workspaces,
        ModuleId::Window,
        ModuleId::Keyboard,
        ModuleId::Media,
        ModuleId::Privacy,
        ModuleId::Shield,
        ModuleId::Failed,
        ModuleId::Volume,
        ModuleId::Network,
        ModuleId::Vpn,
        ModuleId::Bluetooth,
        ModuleId::Battery,
        ModuleId::Peripherals,
        ModuleId::Resources,
        ModuleId::Tray,
        ModuleId::Notifications,
        ModuleId::Osd,
        ModuleId::Quick,
        ModuleId::Displays,
        ModuleId::Custom,
        ModuleId::Timer,
        ModuleId::Clock,
        ModuleId::Power,
    ];

    /// Name in bar.toml (the variant, lower-cased: serde's `rename_all`).
    pub const fn name(self) -> &'static str {
        match self {
            ModuleId::Launcher => "launcher",
            ModuleId::Workspaces => "workspaces",
            ModuleId::Window => "window",
            ModuleId::Keyboard => "keyboard",
            ModuleId::Media => "media",
            ModuleId::Privacy => "privacy",
            ModuleId::Shield => "shield",
            ModuleId::Failed => "failed",
            ModuleId::Volume => "volume",
            ModuleId::Network => "network",
            ModuleId::Vpn => "vpn",
            ModuleId::Bluetooth => "bluetooth",
            ModuleId::Battery => "battery",
            ModuleId::Peripherals => "peripherals",
            ModuleId::Resources => "resources",
            ModuleId::Tray => "tray",
            ModuleId::Notifications => "notifications",
            ModuleId::Osd => "osd",
            ModuleId::Quick => "quick",
            ModuleId::Displays => "displays",
            ModuleId::Custom => "custom",
            ModuleId::Timer => "timer",
            ModuleId::Clock => "clock",
            ModuleId::Power => "power",
        }
    }

    /// Whether a left click opens a control center tab (`modules::table::MODULES`' `tab`).
    pub const fn has_tab(self) -> bool {
        matches!(
            self,
            ModuleId::Shield
                | ModuleId::Failed
                | ModuleId::Volume
                | ModuleId::Network
                | ModuleId::Bluetooth
                | ModuleId::Battery
                | ModuleId::Peripherals
        )
    }

    /// Whether a left press toggles a popup (`modules::table::MODULES`' `popup`).
    pub const fn has_popup(self) -> bool {
        matches!(
            self,
            ModuleId::Media
                | ModuleId::Privacy
                | ModuleId::Shield
                | ModuleId::Volume
                | ModuleId::Network
                | ModuleId::Vpn
                | ModuleId::Bluetooth
                | ModuleId::Battery
                | ModuleId::Peripherals
                | ModuleId::Resources
                | ModuleId::Notifications
                | ModuleId::Quick
                | ModuleId::Timer
                | ModuleId::Clock
                | ModuleId::Power
        )
    }

    /// Whether its popup only opens with the quick module in `modules` (`popup_needs_quick`).
    pub const fn popup_needs_quick(self) -> bool {
        matches!(
            self,
            ModuleId::Shield
                | ModuleId::Volume
                | ModuleId::Network
                | ModuleId::Vpn
                | ModuleId::Bluetooth
                | ModuleId::Battery
                | ModuleId::Peripherals
        )
    }

    /// The modules of a `bar.toml` without `modules`, left to right: every one but the opt-in
    /// modules (`keyboard`, `custom`), which a user names. Left, then the modules that come and go
    /// (the most short-lived first), then the block at the right edge that never moves.
    pub fn defaults() -> Vec<ModuleId> {
        use ModuleId as M;
        vec![
            M::Launcher,
            M::Workspaces,
            M::Window,
            M::Clock,
            M::Tray,
            M::Media,
            M::Timer,
            M::Privacy,
            M::Failed,
            M::Peripherals,
            M::Bluetooth,
            M::Vpn,
            M::Shield,
            M::Resources,
            M::Network,
            M::Volume,
            M::Battery,
            M::Notifications,
            M::Osd,
            M::Quick,
            M::Displays,
            M::Power,
        ]
    }

    /// Whether `[bindings.<module>]` may name it: every module that draws a segment, except the
    /// workspaces, the tray and custom, whose zones are per item, and the quick button, which has the one rule.
    pub fn bindable(self) -> bool {
        !matches!(self, ModuleId::Workspaces | ModuleId::Tray | ModuleId::Custom | ModuleId::Osd | ModuleId::Quick | ModuleId::Displays)
    }
}
