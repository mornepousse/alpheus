//! `CompositorHealth`, the compositor the health read found.

/// The compositor of this session and whether its IPC socket accepts a connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompositorHealth {
    pub name: &'static str,
    /// The environment variable that names it (`SWAYSOCK`…).
    pub var: &'static str,
    pub answers: bool,
}
