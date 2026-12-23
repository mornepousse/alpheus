//! The captive portal: the machine that says one bubble per episode (`model/`) and the glue that
//! carries out its orders.

use alpheus_notify::portal as model;
pub use model::{NetworkConfig, Order, Portal, PortalAsk, bubble};

mod app;
pub(crate) use app::{PortalApp, login, portal_request};
