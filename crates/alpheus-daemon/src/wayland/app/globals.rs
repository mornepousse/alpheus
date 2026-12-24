//! The bound-globals glue: the shared-memory and registry handlers of `App`.
//!
//! A move out of `wayland/mod.rs`, kept verbatim: the ceiling of that file only goes down.
//!
//! See: docs/ARCHITECTURE.md.

use super::*;

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

/// Asked of the compositor actually on the other end of the connection (its own `hyprland_*`
/// globals), never of the environment: an inherited HYPRLAND_INSTANCE_SIGNATURE would mistake sway
/// for Hyprland.
pub(super) fn exclusive_during_grab(globals: &GlobalList) -> bool {
    crate::shell::popup::bar_exclusive_during_grab(
        globals.contents().with_list(|l| crate::shell::popup::is_hyprland(l.iter().map(|g| g.interface.as_str()))),
    )
}

/// The globals the bar cannot draw without: the compositor, layer-shell, shared memory and its
/// first pool; an error names the one that is missing.
pub(super) fn bind_core(globals: &GlobalList, qh: &QueueHandle<App>) -> Result<(CompositorState, LayerShell, Shm, SlotPool), String> {
    let compositor = CompositorState::bind(globals, qh).map_err(|e| format!("wl_compositor: {}", alpheus_base::log::error_word(&e)))?;
    let layers = LayerShell::bind(globals, qh).map_err(|e| format!("layer-shell unavailable: {}", alpheus_base::log::error_word(&e)))?;
    let shm = Shm::bind(globals, qh).map_err(|e| format!("wl_shm: {}", alpheus_base::log::error_word(&e)))?;
    let pool = SlotPool::new(64 * 1024, &shm).map_err(|e| format!("shared buffer: {}", alpheus_base::log::error_word(&e)))?;
    Ok((compositor, layers, shm, pool))
}

delegate_dispatch2!(App);
// wp_viewporter and wp_viewport have no events.
delegate_noop!(App: ignore WpViewporter);
delegate_noop!(App: ignore WpViewport);
delegate_registry!(App);
