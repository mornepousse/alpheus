//! The bar's side of the tray: what the bar does with what the tray reports, and what it asks of it.
//!
//! Never: start a thread, a process or a command; talk to D-Bus directly; route an answer from inside
//! the call that sent it.
//! See: docs/features/tray.md, docs/decisions.md ("A burst of tray changes is redrawn once per frame
//! callback")

use crate::shell::popup::popup_body::PopupBody;
use crate::shell::popup::popup_close::PopupClose;
use crate::wayland::{App, buffers::eligible_for_frame};
use alpheus_bar::input::button::Button;
use alpheus_bar::layout::target::Target;
use alpheus_bar::paint;
use alpheus_bar::state::msg::Msg;
use alpheus_base::log::write as log;
use alpheus_session_bus::tray::icons;
use alpheus_sources::session::tray::gesture::Gesture;
use alpheus_sources::session::tray::item_key::ItemKey;
use alpheus_vocab::popup::anchor::Anchor as PopupAnchor;

use smithay_client_toolkit::compositor::FrameCallbackData;
use smithay_client_toolkit::shell::WaylandSurface;

impl App {
    /// Runs after every tray callback: the bus's timer and idle callbacks (`bus_sync`), and, when
    /// properties are dirty, one frame callback asked on the first bar that can take one, where
    /// they are read again once.
    pub(crate) fn tray_sync(&mut self) {
        self.bus_sync();
        if self.tray.frame_asked() || !self.bus.conn().is_some_and(|c| c.wants_frame()) {
            return;
        }
        let Some(bar) = self.surfaces.iter().find(|s| eligible_for_frame(s.configured, !s.buffers.is_empty(), s.placing)) else {
            return;
        };
        let surface = bar.layer.wl_surface().clone();
        surface.frame(&self.qh, FrameCallbackData(surface.clone()));
        // One pixel of buffer damage, on every compositor: a commit with no damage may get no
        // frame callback at all (Hyprland) or a throttled one (niri, about 1 s). The buffer already
        // attached is not sent again. See docs/decisions.md, "A burst of tray changes is redrawn
        // once per frame callback".
        surface.damage_buffer(0, 0, 1, 1);
        surface.commit();
        self.tray.ask_frame(surface);
    }

    /// The tray icon under `x` on bar `i`, if any.
    pub(crate) fn tray_key_at(&mut self, i: usize, x: f64) -> Option<ItemKey> {
        let e = self.surfaces[i].scale;
        let col = paint::painter::column_under(x, e, self.fonts.advance(e));
        // Each `?` ends the function with None when there is no grid yet or no zone at that column.
        match self.surfaces[i].last.as_ref()?.target_at(col)? {
            Target::TrayItem(key) => Some(key.clone()),
            _ => None,
        }
    }

    /// A gesture at `position` (surface-local, logical pixels) on bar `i`, from button `b`: sent to
    /// the tray icon there, with that position. False when no icon is there, so that the bar's own
    /// click handling applies.
    pub(crate) fn tray_gesture_at(&mut self, i: usize, position: (f64, f64), g: Gesture, b: Button) -> bool {
        let Some(key) = self.tray_key_at(i, position.0) else { return false };
        // Remember the icon's cells (where its menu will hang) and the button that pressed it.
        // `menu_requested` reads them back once the menu opens, which can be later: a failed
        // Activate answers asynchronously. See docs/decisions.md, "A failed Activate opens the
        // menu of the icon that was pressed".
        self.menu.last_icon = self.icon_anchor(i, position.0).map(|(k, a)| (k, a, b));
        if let Some(conn) = self.bus.conn_mut() {
            let out = conn.gesture(&key, g, (position.0 as i32, position.1 as i32));
            self.bus_output(out);
        }
        true
    }

    /// The tray icon under `x` on bar `i`, and the cells it occupies.
    fn icon_anchor(&mut self, i: usize, x: f64) -> Option<(ItemKey, PopupAnchor)> {
        let e = self.surfaces[i].scale;
        let column = paint::painter::column_under(x, e, self.fonts.advance(e));
        let s = &self.surfaces[i];
        // Each `?` ends the function with None when there is no grid yet or no zone at that column.
        let zone = s.last.as_ref()?.zone_at(column)?;
        match &zone.target {
            Target::TrayItem(key) => Some((key.clone(), PopupAnchor { output: s.name.clone(), start: zone.start, end: zone.end })),
            _ => None,
        }
    }
}

/// The remembered press (`menu.last_icon`) if it is `key`'s, taken out of `last`. Whatever its key,
/// the remembered press is spent by this call: a press for a different icon is stale too, since the
/// answer that asked for `key` found it replaced.
pub(super) fn take_icon_for(last: &mut Option<(ItemKey, PopupAnchor, Button)>, key: &ItemKey) -> Option<(ItemKey, PopupAnchor, Button)> {
    match last.take() {
        Some(press) if press.0 == *key => Some(press),
        _ => None,
    }
}

/// The menu asked for by `key`'s item (the answer of a gesture). The remembered press is used up by
/// the answer that opens its menu. A second, late answer, or one that arrives after Escape closed
/// the menu, finds nothing and opens nothing: it must not reopen a menu from a press that was
/// already used.
pub(crate) fn tray_menu_open(app: &mut App, key: &ItemKey) {
    match take_icon_for(&mut app.menu.last_icon, key) {
        Some((key, anchor, button)) => app.menu_requested(key, anchor, button),
        None => log("tray: a menu was asked for an icon no longer under the pointer"),
    }
}

/// The icons rebuilt from the tray's items; the hover cancelled when the grid really changed.
pub(crate) fn tray_icons_redraw(app: &mut App) {
    // An item leaving the tray closes its tooltip at once, whatever else changed, so this
    // comes first and does not depend on the grid built below.
    app.tooltip_item_gone();
    let shown = match app.bus.conn() {
        Some(conn) => icons::icons(conn.items(), &app.bar.config.tray.icons),
        None => Vec::new(),
    };
    if shown.len() != app.bar.tray.len() {
        log(&format!("tray: icons shown: {}", shown.len()));
    }
    // `out.redraw` is set when any property of any item changes (a messenger's unread
    // counter, an icon that animates faster than twice a second), and most of those leave
    // the drawn grid as it was. Only a real change of the grid (`apply` returns true) can
    // have moved or dropped the zone of the icon the pointer rests on, so the hover is
    // cancelled only then, and only when `hover_target_moved` confirms that this very zone
    // is the one that changed.
    let changed = app.bar.apply(Msg::Tray(shown));
    if changed {
        app.dirty = true;
        if app.hover_target_moved() {
            let c = app.hover.cancel();
            app.hover_apply(c);
        }
    }
}

/// The menu's session went with the bus.
pub(crate) fn tray_menu_gone_with_bus(app: &mut App) {
    // The tray is already dropped: a menu on screen
    // closes, and a request still waiting for its layout ends.
    if matches!(app.popup.body(), Some(PopupBody::Menu(_))) {
        app.popup_close(PopupClose::ItemGone);
    }
    app.menu_end();
}

/// A menu closed: on screen it is closed with its reason, a menu never shown only has its request ended.
pub(crate) fn tray_menu_closed(app: &mut App, menu_path_changed: bool) {
    // The item is gone when the tray no longer has it (or no tray is left).
    let gone = match &app.menu.target {
        Some((key, _)) => match app.bus.conn() {
            Some(conn) => conn.item(key).is_none(),
            None => true,
        },
        None => false,
    };
    let why = if gone {
        PopupClose::ItemGone
    } else if menu_path_changed {
        PopupClose::MenuMoved
    } else {
        PopupClose::Timeout
    };
    if matches!(app.popup.body(), Some(PopupBody::Menu(_))) {
        app.popup_close(why);
    } else {
        // The menu was never shown (no layout came in time): only the request is left to end.
        app.menu_end();
        log(&format!("tray: menu not shown ({})", why.text()));
    }
}
