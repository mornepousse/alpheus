//! Notifications' glue: it serves them on the bus, draws them and opens the panel.
//!
//! The centre, its text and the bubbles' rows are the model (`model/`).

use alpheus_notify::notify as model;
use model::bubbles;
use model::center::Center;

/// The notifications server as the daemon runs it: with this feature's centre.
pub(crate) type Notifications = alpheus_session_bus::notify::notifications::Notifications<Center>;

/// The session connection as the daemon runs it.
pub(crate) type SessionConn = alpheus_session_bus::conn::session_conn::SessionConn<Center>;

pub mod app;
pub(crate) use app::{Out, serving, verb};
mod bubble_ctx;
pub mod bubbles_surface;
mod closes;
pub mod panel;
pub mod panel_app;
pub(crate) use panel_app::panel_opened;
mod service;
pub(crate) use bubble_ctx::BubbleCtx;
pub(crate) use bubbles_surface::{BubbleSurface, focused_output};
pub(crate) use panel::Panel;
pub(crate) use service::{
    NotifyService, refresh,
    types::{NoticeOwner, Posting, plain_notice},
};

/// The server on the bus with this centre.
#[cfg(test)]
mod server {
    mod tests;
}
