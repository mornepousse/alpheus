//! `ActCall`, one action on BlueZ, as the panel asks it.

use crate::bluetooth::act::act_method::ActMethod;

/// One action on BlueZ, as the panel asks it; paths are BlueZ object paths (never logged: they
/// embed the device's address).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActCall {
    /// The adapter's `Powered`.
    Powered {
        adapter: String,
        on: bool,
    },
    /// A device's `Trusted`, only ever set to true.
    Trusted {
        device: String,
    },
    StartDiscovery {
        adapter: String,
    },
    StopDiscovery {
        adapter: String,
    },
    /// Forgets a device (unpairs it).
    RemoveDevice {
        adapter: String,
        device: String,
    },
    Connect {
        device: String,
    },
    Disconnect {
        device: String,
    },
    Pair {
        device: String,
    },
    CancelPairing {
        device: String,
    },
}

impl ActCall {
    pub fn method(&self) -> ActMethod {
        match self {
            ActCall::Powered { .. } | ActCall::Trusted { .. } => ActMethod::Set,
            ActCall::StartDiscovery { .. } => ActMethod::StartDiscovery,
            ActCall::StopDiscovery { .. } => ActMethod::StopDiscovery,
            ActCall::RemoveDevice { .. } => ActMethod::RemoveDevice,
            ActCall::Connect { .. } => ActMethod::Connect,
            ActCall::Disconnect { .. } => ActMethod::Disconnect,
            ActCall::Pair { .. } => ActMethod::Pair,
            ActCall::CancelPairing { .. } => ActMethod::CancelPairing,
        }
    }

    /// The action's word in the log line `quick: bluetooth <word> failed (…)`.
    pub fn word(&self) -> &'static str {
        match self {
            ActCall::Powered { .. } => "power",
            ActCall::Trusted { .. } => "trust",
            ActCall::StartDiscovery { .. } => "discovery",
            ActCall::StopDiscovery { .. } => "discovery stop",
            ActCall::RemoveDevice { .. } => "forget",
            ActCall::Connect { .. } => "connect",
            ActCall::Disconnect { .. } => "disconnect",
            ActCall::Pair { .. } => "pair",
            ActCall::CancelPairing { .. } => "cancel pairing",
        }
    }
}
