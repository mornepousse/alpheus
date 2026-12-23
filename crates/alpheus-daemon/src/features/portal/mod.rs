//! The captive portal: the machine that says one bubble per episode (`model/`) and the glue that
//! carries out its orders.

use alpheus_notify::portal as model;
pub use model::{FALLBACK_URL, NetworkConfig, Order, Portal, PortalAsk, bubble, login_url};

mod app;
pub(crate) use app::{PortalApp, login, portal_request};
