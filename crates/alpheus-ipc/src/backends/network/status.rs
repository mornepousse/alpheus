//! `NetStatus`, the Wi-Fi radio's state and the active connections.

use crate::backends::network::connection::Connection;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetStatus {
    pub wifi_enabled: bool,
    pub active: Vec<Connection>,
}
