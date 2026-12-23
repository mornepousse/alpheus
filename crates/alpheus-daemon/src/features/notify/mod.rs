//! Notifications: the centre, its text and the bubbles' rows (`model/`), and the glue that serves
//! them on the bus, draws them and opens the panel.

use alpheus_notify::notify as model;
pub use model::bubbles;
pub use model::{
    Action, BATTERY_TAG, BUCKET, CHAT, Center, CloseReason, DEVICE, DOWNLOAD, EMAIL, Effect, Entry, FAILED_TAG, Incoming, MAX_ACTIONS,
    MAX_APP, MAX_BODY, MAX_BUCKETS, MAX_HINT, MAX_KEY, MAX_LABEL, MAX_LIVE, MAX_SUMMARY, MERGE_WINDOW, NETWORK, NotifyView, RAW_MAX, Shown,
    Timeouts, Urgency, action, app_label, app_text, body_text, bubble_holds, bubble_moves, bubble_start_scale, cap_bytes, glyph_for,
    hint_text, strip_markup, summary_text, timeout,
};

/// The notifications server as the daemon runs it: with this feature's centre.
pub(crate) type Notifications = alpheus_session_bus::session_bus::notifications::Notifications<Center>;

/// The session connection as the daemon runs it.
pub(crate) type SessionConn = alpheus_session_bus::session_bus::conn::SessionConn<Center>;

pub mod app;
pub(crate) use app::{Out, serving, verb};
mod bubble_ctx;
pub mod bubbles_surface;
pub mod panel;
pub mod panel_app;
pub(crate) use panel_app::panel_opened;
mod service;
pub(crate) use bubble_ctx::BubbleCtx;
pub(crate) use bubbles_surface::{BubbleSurface, focused_output};
pub(crate) use panel::Panel;
pub(crate) use service::{NoticeOwner, NotifyService, Posting, refresh};

/// The server on the bus with this centre.
#[cfg(test)]
mod server {
    mod tests;
}
