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
