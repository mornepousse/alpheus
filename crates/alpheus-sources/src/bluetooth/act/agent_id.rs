//! `AgentId`, an agent call waiting for the connection's reply.

/// An agent call waiting for the connection's reply: the incoming call's serial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentId(pub u32);
