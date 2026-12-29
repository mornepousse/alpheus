//! `AgentReply`, the agent's answer to one of BlueZ's requests.

/// The agent's answer to one of BlueZ's requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentReply {
    Ok,
    Rejected,
}
