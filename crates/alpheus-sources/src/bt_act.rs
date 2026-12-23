//! Bluetooth's acting connection as plain data: the calls the panel orders, the methods they are,
//! the agent's requests and replies. No D-Bus: the connection that sends them is `alpheus-sources-dbus`'s.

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

/// Why a call did not succeed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActError {
    /// BlueZ (or the bus) answered this D-Bus error name.
    Remote(String),
    /// BlueZ is not there, or the connection went: the action ends silently.
    Gone,
}

/// An agent call waiting for the connection's reply: the incoming call's serial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentId(pub u32);

/// The agent's answer to one of BlueZ's requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentReply {
    Ok,
    Rejected,
}

/// What BlueZ asks the agent (`org.bluez.Agent1`); `device` is an object path (never logged).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentRequest {
    DisplayPasskey { device: String, passkey: u32 },
    DisplayPinCode { device: String, pincode: String },
    RequestConfirmation { device: String, passkey: u32 },
    RequestAuthorization { device: String },
    RequestPinCode { device: String },
    RequestPasskey { device: String },
    AuthorizeService { device: String },
    Cancel,
    Release,
}
