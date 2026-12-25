//! One way to bind a global, from the start's `GlobalList` or, later, from the `App`'s registry.
//!
//! A feature that is switched on or off while the daemon runs (the night light's gamma manager,
//! the clipboard's data control) binds through this and so works at both times.
//!
//! Never: bind anything itself; it only hands the call to the registry it was given.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

use crate::wayland::app::App;
use smithay_client_toolkit::reexports::client::globals::{BindError, GlobalList};
use smithay_client_toolkit::reexports::client::{Dispatch, Proxy, QueueHandle};
use smithay_client_toolkit::registry::RegistryState;
use std::ops::RangeInclusive;

/// What can bind one global of an interface (not one that has several instances, as `wl_output`).
pub(crate) trait Binder {
    fn bind_one<I, U>(&self, qh: &QueueHandle<App>, version: RangeInclusive<u32>, udata: U) -> Result<I, BindError>
    where
        App: Dispatch<I, U> + 'static,
        I: Proxy + 'static,
        U: Send + Sync + 'static;
}

impl Binder for GlobalList {
    fn bind_one<I, U>(&self, qh: &QueueHandle<App>, version: RangeInclusive<u32>, udata: U) -> Result<I, BindError>
    where
        App: Dispatch<I, U> + 'static,
        I: Proxy + 'static,
        U: Send + Sync + 'static,
    {
        self.bind(qh, version, udata)
    }
}

impl Binder for RegistryState {
    fn bind_one<I, U>(&self, qh: &QueueHandle<App>, version: RangeInclusive<u32>, udata: U) -> Result<I, BindError>
    where
        App: Dispatch<I, U> + 'static,
        I: Proxy + 'static,
        U: Send + Sync + 'static,
    {
        RegistryState::bind_one(self, qh, version, udata)
    }
}
