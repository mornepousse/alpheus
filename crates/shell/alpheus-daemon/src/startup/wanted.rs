//! What the configured modules ask the daemon to start.
//!
//! A module that is not shown costs no thread, child, timer or connection.
//!
//! See: docs/ARCHITECTURE.md ("The core").

use alpheus_bar::state::modules::needs::NeedsOf as _;
use alpheus_bar::state::modules::needs::needs_of;
use alpheus_config::bar::needs::Needs;
use alpheus_config::{bar::module_id::ModuleId, modules::resources::ResourcesConfig, notify::osd_config::OsdConfig};
use alpheus_sources::sound::pipewire::scope::Scope;
use alpheus_sources_dbus::wire::domain::Domain;
use std::time::Duration;

/// The sources this bar.toml needs: a module that isn't shown costs nothing
/// (no thread, no child process, no timer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// The pw-dump child: for the volume module, the OSD with a `volume` or `mic` kind, or the quick
    /// panel's rows.
    pub sound: bool,
    /// The D-Bus domains to read and follow (the quick panel's Wi-Fi row and power profile among
    /// them); empty: no D-Bus thread.
    pub dbus: Vec<Domain>,
    pub resources: bool,
    /// The tray's session-bus connection; false: no connection, no fd, no timer.
    pub tray: bool,
    /// The media module's MPRIS players: on the tray's connection, or on the bar's
    /// link when the tray is off; false: no connection, no rule, no call.
    pub media: bool,
    /// The notifications server and the bell: on the tray's connection, or
    /// on the bar's link when the tray is off; false: no RequestName, no surface, no call.
    pub notifications: bool,
    /// The user manager's failed-units count (the `failed` module): on the tray's connection, or on
    /// the bar's link when the tray is off; false: no connection, no rule, no call.
    pub failed: bool,
}

/// The sources `modules` and, with `osd` among them, the OSD's kinds ask for (`modules::needs::needs_of`).
pub fn wanted(modules: &[ModuleId], osd: &OsdConfig) -> Wanted {
    wanted_for(needs_of(modules, osd))
}

/// What `needs` ask for together (`wanted`; tests give theirs directly).
pub(crate) fn wanted_for(needs: Needs) -> Wanted {
    // In this order, whichever modules ask: with the network module and the panel both, the
    // network domain is read once.
    let dbus = [
        (Needs::NETWORK, Domain::Network),
        (Needs::BLUETOOTH, Domain::Bluetooth),
        (Needs::BATTERY, Domain::Battery),
        (Needs::POWER_PROFILE, Domain::Power),
        (Needs::UNITS, Domain::Units),
    ]
    .into_iter()
    .filter(|(n, _)| needs.contains(*n))
    .map(|(_, d)| d)
    .collect();
    Wanted {
        sound: needs.contains(Needs::SOUND),
        dbus,
        resources: needs.contains(Needs::RESOURCES),
        tray: needs.contains(Needs::TRAY),
        media: needs.contains(Needs::MEDIA),
        notifications: needs.contains(Needs::NOTIFICATIONS),
        failed: needs.contains(Needs::UNITS),
    }
}

/// Whether the camera devices are watched: only with the `privacy` module (no inotify instance,
/// no timer and no scan otherwise).
pub fn camera_wanted(modules: &[ModuleId]) -> bool {
    Needs::of(modules).contains(Needs::CAMERA)
}

/// Whether the compositor source reads the keyboard layout and mode: only with the `keyboard`
/// module, or the `osd` module with `layout` in its kinds (`Needs::KEYBOARD`); otherwise a layout
/// switch publishes nothing, so the main loop does not wake.
pub fn keyboard_wanted(modules: &[ModuleId], osd: &OsdConfig) -> bool {
    keyboard_wanted_for(needs_of(modules, osd))
}

/// `keyboard_wanted` for `needs` (tests give theirs directly).
pub(crate) fn keyboard_wanted_for(needs: Needs) -> bool {
    needs.contains(Needs::KEYBOARD)
}

/// What the sound source publishes for: without the `osd` module and a `volume` or `mic` kind, the
/// bar's sink volume alone (a microphone or a label change wakes nothing).
pub fn sound_scope(modules: &[ModuleId], osd: &OsdConfig) -> Scope {
    if needs_of(modules, osd).contains(Needs::OSD_SCOPE) { Scope::Osd } else { Scope::Bar }
}

pub fn resources_period(c: &ResourcesConfig) -> Duration {
    Duration::from_secs(c.interval)
}
