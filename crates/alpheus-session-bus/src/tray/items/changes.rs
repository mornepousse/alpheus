//! `Changes`, what the host's items did since they were last asked.

/// What changed since the last `take_changes`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// Shown items changed: the bars redraw.
    pub redraw: bool,
    /// Watcher entries accepted / gone (the watcher emits ItemRegistered / ItemUnregistered).
    pub registered: Vec<String>,
    pub unregistered: Vec<String>,
}
