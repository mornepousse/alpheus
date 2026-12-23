//! `Code`, a pairing's code: shown to be typed on the device, or asked to be compared.
//!
//! Never: call BlueZ itself, put a device in a log line, or panic.
//! See: docs/features/quick-settings.md

use alpheus_sources::bluetooth::act::agent_id::AgentId;

/// A pairing's code: shown to be typed on the device, or asked to be compared with the
/// one the device shows (`id` names the BlueZ request the answer goes to).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Code {
    Shown { device: String, text: String },
    Question { device: String, passkey: u32, id: AgentId },
}
