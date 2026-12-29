//! `HealthRead`, what the health section reads from the session, and its one read.

use crate::app::center::tabs::diagnostics::compositor_health::CompositorHealth;
use crate::app::center::tabs::diagnostics::wayland_health::{WaylandHealth, socket_answers, wayland_health};
use alpheus_common::backends::result::BResult;
use alpheus_common::process::compositor;
use alpheus_common::text::clean_line;
use std::ffi::OsString;

/// What the worker found for the cheap health checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthRead {
    /// None: no compositor variable is set.
    pub compositor: Option<CompositorHealth>,
    pub wayland: WaylandHealth,
    /// The systemd user environment's `WAYLAND_DISPLAY` and compositor variable, nothing else.
    pub systemd_env: BResult<Vec<(String, String)>>,
    /// The same two as the TUI's own environment has them.
    pub own_env: Vec<(String, String)>,
}

/// The cheap checks, read from the environment `var` gives (the process's own, in the worker).
pub fn health(b: &crate::backends::set::Backends, var: &dyn Fn(&str) -> Option<OsString>) -> HealthRead {
    let detected = compositor::detect(var);
    let comp = detected.as_ref().map(|c| {
        let (name, v) = c.name();
        CompositorHealth { name, var: v, answers: socket_answers(&c.ipc_socket()) }
    });
    let mut names = vec!["WAYLAND_DISPLAY"];
    if let Some(c) = &comp {
        names.push(c.var);
    }
    let mut own_env = Vec::new();
    for name in &names {
        if let Some(value) = var(name)
            && !value.is_empty()
        {
            own_env.push((name.to_string(), clean_line(&value.to_string_lossy(), 256)));
        }
    }
    HealthRead { compositor: comp, wayland: wayland_health(var), systemd_env: b.diagnostics.session_env(&names), own_env }
}
