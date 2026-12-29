//! `MenuBody`, the tray menu an open popup holds.

use crate::features::tray::Menu;

/// The tray menu an open popup holds. The view (`Menu`) is the tray feature's and no wider than
/// the crate; this is the name a `pub` body may carry.
pub struct MenuBody(pub(crate) Menu);
