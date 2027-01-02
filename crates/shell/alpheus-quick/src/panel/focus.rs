//! `Focus`, the section the panel opens on, and the one a click on a bar module asks for.
//!
//! Never: read a clock, run a command, or panic.
//! See: docs/features/quick-settings.md

use alpheus_bar::layout::target::Target;
use alpheus_config::bar::module_id::ModuleId;
pub use alpheus_vocab::quick::focus::Focus;

/// The section a left click on `target` opens.
pub fn focus_of(target: &Target) -> Focus {
    match target {
        Target::Module(ModuleId::Volume) => Focus::Sound,
        Target::Module(ModuleId::Network | ModuleId::Vpn) => Focus::Wifi,
        Target::Module(ModuleId::Bluetooth) => Focus::Bluetooth,
        Target::Module(ModuleId::Shield) => Focus::Shield,
        Target::Module(ModuleId::Battery | ModuleId::Peripherals) => Focus::Battery,
        _ => Focus::Top,
    }
}
