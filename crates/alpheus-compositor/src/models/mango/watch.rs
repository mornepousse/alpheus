//! `Watch`, which of Mango's two connections a line came from.

/// Which of the two connections a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Watch {
    Monitors,
    Clients,
}
