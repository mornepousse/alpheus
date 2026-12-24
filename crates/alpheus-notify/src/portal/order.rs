//! `Order`, what the portal's machine asks its wiring to do.

/// What the machine asks of its wiring.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// Show the episode's bubble; `wifi`: the primary link is a Wi-Fi.
    Bubble { wifi: bool },
    /// Close the bubble with this id: the portal is over.
    Close(u32),
}
