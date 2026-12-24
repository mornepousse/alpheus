//! `NetState`, what NetworkManager says of the network, for the bar.

use crate::network::link::Link;
use crate::network::reach::Reach;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetState {
    /// NetworkManager is not on the bus: hidden.
    Absent,
    Offline,
    /// The primary connection's kind (the bar shows icons only);
    /// `vpns`: how many other VPNs are active.
    Online {
        link: Link,
        vpns: usize,
        reach: Reach,
        /// NMConnectivityState as read (0 when absent): the portal machine tells an episode's end
        /// (4) from a state that says nothing (0, 1).
        connectivity: u8,
    },
}
