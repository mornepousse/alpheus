//! What the network's state asks of the Wi-Fi detail: plain data the quick panel reads.

/// What the network's state asks of the Wi-Fi detail, read by the quick panel's `live_with`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PortalAsk {
    /// A portal and an opener in `[network] portal`: the `Log in…` row.
    pub login: bool,
    /// A portal or limited connectivity: opening the detail asks NetworkManager to check again.
    pub recheck: bool,
}
