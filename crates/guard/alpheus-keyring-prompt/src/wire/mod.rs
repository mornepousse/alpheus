//! What goes over the session bus: the prompter's connection and the encrypted password exchange.
//!
//! The connection serves the prompter's interface; the exchange carries the password.

pub mod bus;
pub mod exchange;
