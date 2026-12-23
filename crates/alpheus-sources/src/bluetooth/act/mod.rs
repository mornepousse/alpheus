//! Bluetooth's acting connection as plain data: the calls the panel orders, the methods they are,
//! the agent's requests and replies. No D-Bus: the connection that sends them is `alpheus-sources-dbus`'s.

pub mod act_call;
pub mod act_error;
pub mod act_method;
pub mod agent_id;
pub mod agent_reply;
pub mod agent_request;
