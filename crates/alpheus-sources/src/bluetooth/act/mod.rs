//! Bluetooth's acting connection as plain data, with no D-Bus in it.
//!
//! The calls the panel orders, the methods they are,
//! the agent's requests and replies. The connection that sends them is `alpheus-sources-dbus`'s.

pub mod act_call;
pub mod act_error;
pub mod act_method;
pub mod agent_id;
pub mod agent_reply;
pub mod agent_request;
