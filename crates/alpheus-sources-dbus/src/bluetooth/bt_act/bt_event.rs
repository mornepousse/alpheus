//! `BtEvent`, what Bluetooth's acting connection tells the loop.

use alpheus_sources::bluetooth::act::act_call::ActCall;
use alpheus_sources::bluetooth::act::act_error::ActError;
use alpheus_sources::bluetooth::act::agent_id::AgentId;
use alpheus_sources::bluetooth::act::agent_request::AgentRequest;

/// What `BtAct::read` delivers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtEvent {
    Answer {
        call: ActCall,
        result: Result<(), ActError>,
    },
    Agent {
        id: AgentId,
        request: AgentRequest,
    },
    /// The connection went; every call in flight was answered `Gone` first.
    Closed,
}
