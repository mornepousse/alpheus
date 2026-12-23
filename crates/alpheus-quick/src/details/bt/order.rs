//! `BtOrder`, what the panel asks of BlueZ's acting connection.
//!
//! Never: call BlueZ itself, put a device in a log line, or panic.
//! See: docs/features/quick-settings.md

use alpheus_sources::bluetooth::act::act_call::ActCall;
use alpheus_sources::bluetooth::act::agent_id::AgentId;
use alpheus_sources::bluetooth::act::agent_reply::AgentReply;

/// What the panel asks of the acting connection: a call to BlueZ, the agent's answer to one of
/// BlueZ's requests, or to stop waiting for a call's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtOrder {
    Call(ActCall),
    Reply(AgentId, AgentReply),
    /// Stop waiting for this call's answer (the acting connection's `forget`): nothing goes on the
    /// bus, and the answer, if it comes late, is dropped.
    Forget(ActCall),
}
