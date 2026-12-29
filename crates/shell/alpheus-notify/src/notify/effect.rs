//! `Effect`, what the D-Bus side must emit, and its form on the wire.

use crate::notify::close_reason::CloseReason;
use alpheus_sources::session::wire::Wire;

/// What the D-Bus side must emit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Closed(u32, CloseReason),
    Invoked(u32, String),
}

/// What the wire says of an effect of the centre.
impl From<Effect> for Wire {
    fn from(e: Effect) -> Wire {
        match e {
            Effect::Closed(id, reason) => Wire::Closed(id, reason as u32),
            Effect::Invoked(id, key) => Wire::Invoked(id, key),
        }
    }
}
