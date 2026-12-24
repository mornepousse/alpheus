//! `Applied`, how a saved change reached what is running.

/// How a change reached what is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    /// In effect now.
    Now,
    /// Saved; nothing running reads it before the next start.
    AtNextStart,
    /// The change starts or stops a source: the daemon restarts after a confirmation, for this reason.
    Restart(&'static str),
}
