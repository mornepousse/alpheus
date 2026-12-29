//! The captive portal's glue: it carries out the orders of the machine.
//!
//! The machine (`model/`) says one bubble per episode.

mod app;
pub(crate) use app::{PortalApp, login, portal_request};

#[cfg(test)]
mod tests;
