//! The tray's side of the connection, as the wiring uses it: its items, its menu, its gestures.

use super::SessionConn;
use crate::conn::bus_output::BusOutput;
use crate::tray::items::Item;
use crate::tray::menu_session::MenuSession;
use crate::tray::role::Role;
use crate::tray::router::Tray;
use alpheus_sources::session::centre::Centre;
use alpheus_sources::session::tray::gesture::Gesture;
use alpheus_sources::session::tray::item_key::ItemKey;

impl<C: Centre> SessionConn<C> {
    pub fn items(&self) -> &[Item] {
        self.tray.as_ref().map_or(&[], Tray::items)
    }

    pub fn item(&self, key: &ItemKey) -> Option<&Item> {
        self.tray.as_ref().and_then(|t| t.item(key))
    }

    pub fn role(&self) -> Option<&Role> {
        self.tray.as_ref().map(Tray::role)
    }

    pub fn menu(&self) -> Option<&MenuSession> {
        self.tray.as_ref().and_then(Tray::menu)
    }

    /// Something of the tray is dirty (an item's property, the open menu's layout): the wiring
    /// asks for one frame.
    pub fn wants_frame(&self) -> bool {
        self.tray.as_ref().is_some_and(Tray::wants_frame)
    }

    /// A frame callback: the host's dirty properties re-read.
    pub fn on_frame(&mut self) -> BusOutput {
        if let Some(tray) = self.tray.as_mut() {
            tray.on_frame(&mut self.bus);
        }
        self.settled()
    }

    /// Runs the gesture; `open_menu` at once or when Activate's answer is an error reply. The
    /// calls leave at once (flushed).
    pub fn gesture(&mut self, key: &ItemKey, g: Gesture, at: (i32, i32)) -> BusOutput {
        let mut out = match self.tray.as_mut() {
            Some(tray) => tray.gesture(&mut self.bus, key, g, at),
            None => BusOutput::default(),
        };
        out.merge(self.settled());
        out
    }

    /// Opens `key`'s menu (one at a time); false when the item is gone or has no Menu.
    pub fn open_menu(&mut self, key: &ItemKey) -> bool {
        let opened = self.tray.as_mut().is_some_and(|t| t.open_menu(&mut self.bus, key));
        if opened {
            self.settle_deferred();
        }
        opened
    }

    pub fn menu_submenu(&mut self, id: i32) {
        if self.tray.as_mut().is_some_and(|t| t.menu_submenu(&mut self.bus, id)) {
            self.settle_deferred();
        }
    }

    pub fn menu_click(&mut self, id: i32, timestamp: u32) {
        if self.tray.as_mut().is_some_and(|t| t.menu_click(&mut self.bus, id, timestamp)) {
            self.settle_deferred();
        }
    }

    pub fn close_menu(&mut self) {
        if self.tray.as_mut().is_some_and(|t| t.close_menu(&mut self.bus)) {
            self.settle_deferred();
        }
    }
}
