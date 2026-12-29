//! `ActMethod`, every method the Bluetooth actions connection may call.

/// Every method this connection may call, exhaustively (pinned by tests/guardrails.rs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActMethod {
    GetNameOwner,
    Set,
    StartDiscovery,
    StopDiscovery,
    RemoveDevice,
    Connect,
    Disconnect,
    Pair,
    CancelPairing,
    RegisterAgent,
    UnregisterAgent,
}

impl ActMethod {
    pub const ALL: [ActMethod; 11] = [
        ActMethod::GetNameOwner,
        ActMethod::Set,
        ActMethod::StartDiscovery,
        ActMethod::StopDiscovery,
        ActMethod::RemoveDevice,
        ActMethod::Connect,
        ActMethod::Disconnect,
        ActMethod::Pair,
        ActMethod::CancelPairing,
        ActMethod::RegisterAgent,
        ActMethod::UnregisterAgent,
    ];

    /// The D-Bus member.
    pub fn name(self) -> &'static str {
        match self {
            ActMethod::GetNameOwner => "GetNameOwner",
            ActMethod::Set => "Set",
            ActMethod::StartDiscovery => "StartDiscovery",
            ActMethod::StopDiscovery => "StopDiscovery",
            ActMethod::RemoveDevice => "RemoveDevice",
            ActMethod::Connect => "Connect",
            ActMethod::Disconnect => "Disconnect",
            ActMethod::Pair => "Pair",
            ActMethod::CancelPairing => "CancelPairing",
            ActMethod::RegisterAgent => "RegisterAgent",
            ActMethod::UnregisterAgent => "UnregisterAgent",
        }
    }
}
