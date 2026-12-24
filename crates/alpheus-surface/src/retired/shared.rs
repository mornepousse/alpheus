//! `Shared`, whether someone else still holds a Wayland object.

use smithay_client_toolkit::reexports::client::Proxy;
use smithay_client_toolkit::reexports::client::protocol::wl_keyboard;
use std::sync::Arc;

/// Whether someone besides this handle still holds the object.
pub trait Shared {
    fn shared(&self) -> bool;
}

/// Its user data's other holders: wayland-backend's object map (until `delete_id`), the repeat
/// timer's closure, a queued event.
impl Shared for wl_keyboard::WlKeyboard {
    fn shared(&self) -> bool {
        self.object_data().is_some_and(|d| Arc::strong_count(d) > 1)
    }
}
