//! `Reach`, what the bar shows of NetworkManager's connectivity.

/// What the bar shows of NetworkManager's connectivity: portal (2), limited (3), or nothing to say
/// (0, 1, 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    Full,
    Limited,
    /// Behind a captive portal; `uri`: NetworkManager's check address, only in this state.
    Portal {
        uri: Option<Box<str>>,
    },
}
