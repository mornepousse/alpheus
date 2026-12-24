//! `Effect`, what the loop must do after a call or an exit.

use alpheus_common::polkit_request::request::Request;
use dbus::Message;

/// What the loop must do after a call or an exit.
pub enum Effect {
    Send(Message),
    Start(Request),
    /// SIGTERM the running prompt.
    Stop,
}
