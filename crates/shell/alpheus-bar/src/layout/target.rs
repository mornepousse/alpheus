//! `Target`, what a click on a zone reaches: a workspace, a module or a tray icon.

use alpheus_config::bar::module_id::ModuleId;
use alpheus_sources::session::tray::item_key::ItemKey;

/// What a click targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Workspace {
        reference: String,
        output: String,
    },
    /// A whole system module (volume, network…): `actions` decides by button.
    Module(ModuleId),
    /// The cells of a module that has no click zone of its own (the window; the clock without the
    /// calendar) but a binding: it takes no click of its own (`actions::command` and
    /// `actions::module_popup_of` ignore it), only its bindings' (`actions::bound::bound`).
    Passive(ModuleId),
    /// One tray icon: its gestures go to the application, never a command.
    TrayItem(ItemKey),
    /// One declared `[[custom]]` slot: its clicks run that slot's commands and hover shows its tooltip.
    CustomSlot(String),
}
