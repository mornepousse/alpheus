//! `AgentRequest`, what BlueZ asks the agent.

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
