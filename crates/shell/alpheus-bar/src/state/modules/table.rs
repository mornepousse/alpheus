//! `MODULES`, the table itself: one row per `ModuleId`, in its declaration order. Data only; what a row is and how
//! one is looked up is `modules/mod.rs`.

use crate::input::tooltips;
use crate::layout::battery;
use crate::layout::grid::group_kind::GroupKind;
use crate::layout::grid::hue::Hue;
use crate::layout::segments::workspaces::workspaces;
use crate::layout::segments::{self, bar_clock, window};
use crate::state::modules::{ModuleSpec, row};
use alpheus_config::bar::{module_id::ModuleId, needs::Needs};
use alpheus_vocab::popup::module_popup::ModulePopup;

pub(crate) const COUNT: usize = ModuleId::ALL.len();

pub(crate) static MODULES: [ModuleSpec; COUNT] = [
    ModuleSpec {
        segment: Some(|_, _| Some(segments::launcher())),
        tooltip: Some(tooltips::launcher),
        ..row(ModuleId::Launcher, "launcher", GroupKind::Launcher)
    },
    ModuleSpec {
        segment: Some(|bar, output| workspaces(&bar.compositor, &bar.config.workspaces, output)),
        ..row(ModuleId::Workspaces, "workspaces", GroupKind::Workspaces)
    },
    ModuleSpec {
        hue: Some(Hue::Purple),
        segment: Some(|bar, _| window(&bar.compositor, bar.module_colors)),
        tooltip: Some(tooltips::window),
        ..row(ModuleId::Window, "window", GroupKind::Title)
    },
    // The layout and the bind mode from the compositor's own state; display only, so no tab, popup
    // nor click, and no hue (a neutral status, like the bell).
    ModuleSpec {
        segment: Some(|bar, _| segments::keyboard(&bar.compositor, &bar.config.keyboard)),
        needs: Needs::KEYBOARD,
        ..row(ModuleId::Keyboard, "keyboard", GroupKind::Status)
    },
    ModuleSpec {
        hue: Some(Hue::Purple),
        segment: Some(|bar, _| segments::media(bar.media.as_ref(), bar.module_colors)),
        tooltip: Some(tooltips::media),
        popup: Some(ModulePopup::Media),
        needs: Needs::MEDIA,
        ..row(ModuleId::Media, "media", GroupKind::Media)
    },
    ModuleSpec {
        segment: Some(|bar, _| segments::privacy(&bar.privacy)),
        tooltip: Some(tooltips::privacy),
        popup: Some(ModulePopup::Privacy),
        needs: Needs::SOUND.or(Needs::CAMERA),
        ..row(ModuleId::Privacy, "privacy", GroupKind::Privacy)
    },
    ModuleSpec {
        hue: Some(Hue::Green),
        segment: Some(|bar, _| segments::shield(bar.shield.and_then(|v| v.state))),
        tab: Some("network"),
        popup: Some(ModulePopup::Quick),
        popup_needs_quick: true,
        tooltip: Some(tooltips::shield),
        ..row(ModuleId::Shield, "shield", GroupKind::Shield)
    },
    // `󰀦 N` in the error role, nothing at 0; a click opens the Diagnostics tab.
    ModuleSpec {
        tab: Some("diagnostics"),
        segment: Some(|bar, _| segments::failed(&bar.failed)),
        needs: Needs::UNITS,
        tooltip: Some(tooltips::failed),
        ..row(ModuleId::Failed, "failed", GroupKind::Failed)
    },
    ModuleSpec {
        hue: Some(Hue::Blue),
        tab: Some("sound"),
        segment: Some(|bar, _| segments::volume(&bar.sound, &bar.config.volume, bar.module_colors)),
        popup: Some(ModulePopup::Quick),
        popup_needs_quick: true,
        needs: Needs::SOUND,
        tooltip: Some(tooltips::volume),
        ..row(ModuleId::Volume, "volume", GroupKind::Status)
    },
    ModuleSpec {
        hue: Some(Hue::Cyan),
        tab: Some("network"),
        segment: Some(|bar, _| segments::network(&bar.network, !bar.config.modules.contains(&ModuleId::Vpn), bar.module_colors)),
        popup: Some(ModulePopup::Quick),
        popup_needs_quick: true,
        needs: Needs::NETWORK,
        tooltip: Some(tooltips::network),
        ..row(ModuleId::Network, "network", GroupKind::Status)
    },
    // Apart from `network`, which is in the block that never moves: drawn only while a VPN is up.
    ModuleSpec {
        segment: Some(|bar, _| segments::vpn(&bar.network)),
        popup: Some(ModulePopup::Quick),
        popup_needs_quick: true,
        needs: Needs::NETWORK,
        tooltip: Some(tooltips::vpn),
        ..row(ModuleId::Vpn, "vpn", GroupKind::Status)
    },
    ModuleSpec {
        hue: Some(Hue::Purple),
        tab: Some("bluetooth"),
        segment: Some(|bar, _| segments::bluetooth(&bar.bluetooth, &bar.config.bluetooth, bar.module_colors)),
        popup: Some(ModulePopup::Quick),
        popup_needs_quick: true,
        needs: Needs::BLUETOOTH,
        tooltip: Some(tooltips::bluetooth),
        ..row(ModuleId::Bluetooth, "bluetooth", GroupKind::Status)
    },
    ModuleSpec {
        hue: Some(Hue::Green),
        tab: Some("power"),
        segment: Some(|bar, _| {
            let devices = (!bar.config.modules.contains(&ModuleId::Peripherals)).then_some(&bar.config.battery);
            battery::chip(&bar.battery, devices, bar.module_colors)
        }),
        popup: Some(ModulePopup::Quick),
        popup_needs_quick: true,
        needs: Needs::BATTERY,
        tooltip: Some(battery::tooltip),
        ..row(ModuleId::Battery, "battery", GroupKind::Status)
    },
    ModuleSpec {
        hue: Some(Hue::Green),
        tab: Some("power"),
        segment: Some(|bar, _| battery::peripherals(&bar.battery, &bar.config.battery, bar.module_colors)),
        popup: Some(ModulePopup::Quick),
        popup_needs_quick: true,
        needs: Needs::BATTERY,
        tooltip: Some(battery::tooltip),
        ..row(ModuleId::Peripherals, "peripherals", GroupKind::Status)
    },
    ModuleSpec {
        hue: Some(Hue::Orange),
        segment: Some(|bar, _| segments::resources::resources(&bar.resources, &bar.config.resources, bar.module_colors)),
        popup: Some(ModulePopup::Resources),
        needs: Needs::RESOURCES,
        tooltip: Some(tooltips::resources),
        ..row(ModuleId::Resources, "resources", GroupKind::Resources)
    },
    ModuleSpec {
        segment: Some(|bar, _| segments::tray::tray(&bar.tray, &bar.config.tray)),
        needs: Needs::TRAY,
        ..row(ModuleId::Tray, "tray", GroupKind::Tray)
    },
    ModuleSpec {
        segment: Some(|bar, _| segments::notifications(bar.notifications.as_ref())),
        popup: Some(ModulePopup::Panel),
        needs: Needs::NOTIFICATIONS,
        tooltip: Some(tooltips::notifications),
        ..row(ModuleId::Notifications, "notifications", GroupKind::Status)
    },
    // The OSD draws its own surface (osd/surface.rs), never in the bar. Its sources are its kinds'
    // (`needs_of`), not the row's.
    row(ModuleId::Osd, "osd", GroupKind::Status),
    // The quick panel is a popup (quick/mod.rs); its cell is one glyph (`[quick] glyph`) that opens it
    // whole. It reads the sink list, NetworkManager (the Wi-Fi row), BlueZ (the Bluetooth row) and the
    // power profile.
    ModuleSpec {
        segment: Some(|bar, _| segments::quick(&bar.config.quick)),
        popup: Some(ModulePopup::Quick),
        needs: Needs::SOUND.or(Needs::NETWORK).or(Needs::BLUETOOTH).or(Needs::POWER_PROFILE),
        ..row(ModuleId::Quick, "quick", GroupKind::Status)
    },
    // The screens are read and changed through the output protocol (features/displays/app.rs), never drawn.
    row(ModuleId::Displays, "displays", GroupKind::Status),
    // Push-driven custom slots (`[[custom]]` + `alpheus-launch --custom <id>`).
    ModuleSpec {
        segment: Some(|bar, _| segments::custom::custom(&bar.custom, &bar.config.custom, bar.config.tooltips)),
        ..row(ModuleId::Custom, "custom", GroupKind::Custom)
    },
    // The focus timer's chip (see timer/mod.rs); its popup is timer/popup/mod.rs.
    ModuleSpec {
        hue: Some(Hue::Yellow),
        segment: Some(|bar, _| segments::timer(bar.timer.as_ref(), bar.module_colors)),
        tooltip: Some(tooltips::timer),
        popup: Some(ModulePopup::Timer),
        ..row(ModuleId::Timer, "timer", GroupKind::Timer)
    },
    ModuleSpec {
        segment: Some(|bar, _| Some(bar_clock(bar))),
        popup: Some(ModulePopup::Calendar),
        tooltip: Some(tooltips::clock),
        ..row(ModuleId::Clock, "clock", GroupKind::Clock)
    },
    // ⏻ alone; no segment when `[quick]` has no session command.
    ModuleSpec {
        segment: Some(|bar, _| segments::power(&bar.config)),
        popup: Some(ModulePopup::Power),
        ..row(ModuleId::Power, "power", GroupKind::Power)
    },
];
