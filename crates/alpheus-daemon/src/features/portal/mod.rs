//! The captive portal: the machine that says one bubble per episode (`model/`) and the glue that
//! carries out its orders.

mod app;
pub(crate) use app::{PortalApp, login, portal_request};

#[cfg(test)]
mod tests;
