//! The bar modules whose left click toggles a popup of their own.
//!
//! See: docs/features/bar.md

/// A bar module whose left click toggles a popup of its own: the clock's calendar, the media
/// popup, the notifications panel, the quick settings panel, the ⏻ power menu, the privacy
/// popup. It is the anchor's and the press race's single source of truth (wayland/app/mod.rs
/// `module_popup_at`, `closed_by_done`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulePopup {
    Calendar,
    /// The media module's popup.
    Media,
    /// The bell's panel.
    Panel,
    /// The quick settings panel: the volume, network and Bluetooth modules.
    Quick,
    /// The ⏻ power menu: the power button.
    Power,
    /// The privacy popup: the privacy module.
    Privacy,
    /// The resources popup: the resources module.
    Resources,
    /// The timer chip's popup.
    Timer,
}
