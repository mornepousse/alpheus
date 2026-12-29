//! `BusOutput`, what the wiring must do after a callback of the session connection.
//!
//! It holds the tray's
//! changes and what each client reported, merged in the order the callbacks come.
//!
//! Never: carry a payload that is not already on the bar's side (a view, a count, a key): the
//! wiring reads it once and drops it.
//!
//! See: docs/ARCHITECTURE.md ("One session bus owner").

use alpheus_common::theme::mode::Mode;
use alpheus_sources::session::tray::item_key::ItemKey;
use alpheus_vocab::media::media_view::MediaView;
use alpheus_vocab::notify::notify_view::NotifyView;

/// What the wiring must do after a callback of the connection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BusOutput {
    /// The tray's items changed: rebuild Msg::Tray and redraw the bars.
    pub redraw: bool,
    /// Open this item's menu (right click, ItemIsMenu, a failed Activate).
    pub open_menu: Option<ItemKey>,
    /// The open menu's layout changed (arrived, grafted, patched): repaint it.
    pub menu_changed: bool,
    /// The open menu must close (2 s without an answer, its item gone).
    pub close_menu: bool,
    /// `close_menu` is for its item's `Menu` path moving under it (a duplicate registration),
    /// never a real timeout: the wiring must not log it as one.
    pub menu_path_changed: bool,
    /// The session bus closed: everything on it is gone for good (the wiring logs once and drops
    /// the connection).
    pub bus_closed: bool,
    /// The portal's color-scheme changed (`mode = "auto"`): the wiring re-resolves.
    pub appearance: Option<Mode>,
    /// The media module's view changed: Some(None) hides it, Some(Some(v)) shows v.
    pub media: Option<Option<MediaView>>,
    /// The notifications server's view changed: the bell repaints.
    pub notifications: Option<NotifyView>,
    /// The bubbles to show changed (shown, replaced, expired, all gone): the wiring re-syncs them.
    pub bubbles: bool,
    /// The user manager's failed-units count changed: Some(None) is unknown.
    pub user_units: Option<Option<u32>>,
}

impl BusOutput {
    pub fn merge(&mut self, other: BusOutput) {
        self.redraw |= other.redraw;
        if other.open_menu.is_some() {
            self.open_menu = other.open_menu;
        }
        self.menu_changed |= other.menu_changed;
        self.close_menu |= other.close_menu;
        self.menu_path_changed |= other.menu_path_changed;
        self.bus_closed |= other.bus_closed;
        if other.appearance.is_some() {
            self.appearance = other.appearance;
        }
        if other.media.is_some() {
            self.media = other.media;
        }
        if other.notifications.is_some() {
            self.notifications = other.notifications;
        }
        self.bubbles |= other.bubbles;
        if other.user_units.is_some() {
            self.user_units = other.user_units;
        }
    }
}
