//! The pointer on the bar and on its popups: presses, the wheel and the hover (tooltips).
//!
//! Never: run anything from here but through `click`, which keeps to the allowlist.
//! See: docs/features/bar.md.

use super::*;

impl PointerHandler for App {
    fn pointer_frame(&mut self, conn: &Connection, qh: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for ev in events {
            if self.launcher_guarded("pointer", |app| app.launcher_pointer(conn, ev)).unwrap_or(true) {
                continue;
            }
            if self.notes_guarded("pointer", |app| app.notes_pointer(conn, ev)).unwrap_or(true) {
                continue;
            }
            if self.select_guarded("pointer", |app| app.select_pointer(conn, ev)).unwrap_or(true) {
                continue;
            }
            if self.pick_guarded("pointer", |app| app.pick_pointer(conn, ev)).unwrap_or(true) {
                continue;
            }
            if small::pointer(self, conn, ev) {
                continue;
            }
            if self.popup.as_ref().is_some_and(|p| p.wl_surface() == &ev.surface) {
                if let (PointerEventKind::Enter { .. }, Some(p)) = (&ev.kind, &self.pointer) {
                    let _ = p.set_cursor(conn, CursorIcon::Default);
                }
                // THIS press's own time — never the bar's
                // `last_press`, the click that asked the popup to open — so a mouse click running
                // a menu entry sends dbusmenu's `Event` with the click's own timestamp.
                if let PointerEventKind::Press { time, .. } = &ev.kind {
                    self.popup_press_time = *time;
                }
                // The popup's OWN wheel accumulator, never the bar's
                // `self.wheel`: a notch half-scrolled on the bar must not carry into a menu, or
                // the other way around.
                let kind = self.popup.as_mut().and_then(|open| popup_pointer_kind(&mut open.wheel, &ev.kind));
                if let Some(kind) = kind {
                    self.popup_pointer_event(&ev.surface, ev.position, kind);
                }
                continue;
            }
            let Some((i, ev)) = self.bar_pointer(&ev.surface, ev) else { continue };
            match &ev.kind {
                PointerEventKind::Enter { .. } => {
                    if let Some(p) = &self.pointer {
                        let _ = p.set_cursor(conn, CursorIcon::Default);
                    }
                    self.hover_moved(i, ev.position.0);
                }
                PointerEventKind::Motion { .. } => self.hover_moved(i, ev.position.0),
                PointerEventKind::Press { button, serial, time } => {
                    self.last_press = Some((*serial, *time, ev.position));
                    let c = self.hover.cancel();
                    self.hover_apply(c);
                    // A click on the bar while the launcher is open is a click
                    // outside it: close first, then the bar's own action — but
                    // the same press must not then reopen it through the
                    // launcher button (`click`'s `launcher_was_open`).
                    let launcher_was_open = self.launcher_is_open();
                    if launcher_was_open {
                        self.launcher_guarded("click outside", |app| app.launcher_close(CloseReason::ClickOutside));
                    }
                    // The quick notepad too: a click on the bar is a click outside it. The launcher
                    // button then opens the launcher (opening one closes the other): only the
                    // launcher's own close swallows its button.
                    if self.notes_is_open() {
                        self.notes_guarded("click outside", |app| app.notes_close(CloseReason::ClickOutside));
                    }
                    let pressed_icon = self.tray_key_at(i, ev.position.0);
                    // A press that hits no icon drops
                    // `menu.last_icon` — a failed Activate answered late, for whatever icon was
                    // pressed before this one, must not open a menu once the user has pressed
                    // elsewhere on the bar meanwhile.
                    if pressed_icon.is_none() {
                        self.menu.last_icon = None;
                    }
                    let b = actions::button(*button);
                    let menu_shown_for = match self.popup_body() {
                        Some(PopupBody::Menu(_)) => self.menu.target.as_ref().map(|(k, _)| k),
                        _ => None,
                    };
                    let only_closes = closes_own_menu(menu_shown_for, pressed_icon.as_ref(), b, self.menu.opened_by)
                        || closed_recently(self.menu.recently_closed.as_ref(), pressed_icon.as_ref(), b, Instant::now());
                    // A press on the bar is delivered to it even while one of its popups grabs
                    // the pointer (same client): it is a click outside that popup —
                    // except a module popup's own second click: its toggle closes it.
                    let pressed_popup = b.and_then(|b| self.module_popup_at(i, ev.position.0, b)).map(|(p, _, _)| p);
                    let toggles_own_popup = pressed_popup.is_some() && pressed_popup == self.popup_body().and_then(PopupBody::module_popup);
                    if self.popup.is_some() {
                        // Where the compositor delivered it: a press meant for the popup but handed
                        // to the bar (seen on Hyprland) shows here, at a row below the bar's own.
                        log(&format!("popup: press on the bar at ({:.0}, {:.0})", ev.position.0, ev.position.1));
                        if !toggles_own_popup {
                            self.popup_close(PopupClose::OutsideClick);
                        }
                    }
                    // A menu asked for but not shown yet dies with any press on the bar (a menu
                    // shown has just ended with its popup).
                    if self.menu.target.is_some() {
                        self.menu_end();
                    }
                    // Consumed by a matching press, and just as irrelevant to any
                    // other one — never reused by a later, unrelated press. Cleared AFTER the
                    // close above: a close this press performs itself needs no record (only a
                    // compositor `done` arriving ahead of the press does), else a quick reopen
                    // on the same icon would be swallowed.
                    self.menu.recently_closed = None;
                    let popup_only_closes = closed_by_done(&mut self.recently_closed_popup, pressed_popup, Instant::now());
                    if only_closes || popup_only_closes {
                        continue; // the menu's own icon: closed, never reopened (docs/decisions.md)
                    }
                    if let Some(b) = b
                        && !self.tray_gesture_at(i, ev.position, actions::tray_gesture(b), b)
                    {
                        self.click(qh, i, ev.position.0, b, launcher_was_open);
                    }
                }
                PointerEventKind::Axis { horizontal, vertical, .. } => {
                    if let Some(b) = self.wheel.add(vertical.absolute, vertical.discrete, vertical.value120)
                        && !self.tray_gesture_at(i, ev.position, actions::tray_gesture(b), b)
                    {
                        self.click(qh, i, ev.position.0, b, false);
                    }
                    // The horizontal axis only scrolls tray icons.
                    let h = self.hwheel.add(horizontal.absolute, horizontal.discrete, horizontal.value120);
                    if let (Some(b), Some(g)) = (h, h.and_then(actions::tray_horizontal)) {
                        self.tray_gesture_at(i, ev.position, g, b);
                    }
                    // End of gesture (notched wheel released, touchpad
                    // lifted): nothing to carry over to the next gesture.
                    if vertical.stop {
                        self.wheel.stop();
                    }
                    if horizontal.stop {
                        self.hwheel.stop();
                    }
                }
                PointerEventKind::Leave { .. } => {
                    self.wheel.stop();
                    self.hwheel.stop();
                    let c = self.hover.cancel();
                    self.hover_apply(c);
                }
                _ => {}
            }
        }
    }
}

impl App {
    /// The pointer moved on bar `i` at `x`: over a tray icon or a module with a tooltip, the
    /// tooltip's timer (only with tooltips on, and never while a grabbing popup or the launcher is
    /// open: no tooltip could show then).
    fn hover_moved(&mut self, i: usize, x: f64) {
        let busy = self.popup.as_ref().is_some_and(|p| p.grab) || self.launcher_is_open() || self.notes_is_open();
        let tooltips = self.bar.config.tooltips && !busy;
        let e = self.surfaces[i].scale;
        let column = painter::column_under(x, e, self.fonts.advance(e));
        // Borrowed from `self.surfaces[i]`: resting on the same
        // zone allocates nothing, `Hover::moved` only clones the key and the output name on Arm.
        let found = self.surfaces[i].last.as_ref().and_then(|g| hover::over(tooltips, g, column));
        let c = self.hover.moved(found, &self.surfaces[i].name, Instant::now());
        if matches!(c, HoverChange::Arm(_)) {
            // This surface's own identity, known here precisely: `hover_fire`, run later by its timer, must find the SAME bar back
            // by this, never by re-deriving it from a name that could have changed meanwhile.
            self.hover_surface = Some(self.surfaces[i].layer.wl_surface().clone());
        }
        self.hover_apply(c);
    }

    /// Arm: the timer at that instant (a tooltip shown for another icon goes); Cancel: no timer, no tooltip.
    pub(crate) fn hover_apply(&mut self, c: HoverChange) {
        let tooltip_shown = matches!(self.popup_body(), Some(PopupBody::Tooltip(_)));
        let deadline = match c {
            HoverChange::Nothing => return,
            HoverChange::Arm(at) => Some(at),
            HoverChange::Cancel => {
                self.hover_surface = None;
                None
            }
        };
        if tooltip_shown {
            self.popup_close(PopupClose::HoverEnded);
        }
        self.hover_timer.sync_opt(self.loop_handle.as_ref(), deadline, App::hover_fire);
    }

    /// The tooltip's item left the tray: its tooltip goes. A module's tooltip never goes with the tray.
    pub(crate) fn tooltip_item_gone(&mut self) {
        let Some(open) = self.popup.as_ref() else { return };
        if !matches!(open.body, PopupBody::Tooltip(_)) {
            return;
        }
        // A Tooltip popup is always paired with `menu.tooltip_owner` (set together in `hover_fire`,
        // cleared together in `popup_close`). Should that ever break, the tooltip closes rather
        // than the daemon panicking. `self.tray` can be None: the session bus just closed,
        // taking every item with it.
        let tray = self.tray.as_ref();
        if hover::owner_gone(self.menu.tooltip_owner.as_ref(), |key| tray.is_some_and(|t| t.item(key).is_some())) {
            self.popup_close(PopupClose::ItemGone);
        }
    }

    /// True when the icon or module `Hover` is tracking (armed, or already shown as a tooltip) lost its
    /// zone, or moved to different columns, in the grid `self.bar` would now paint for the
    /// surface it was armed on — found by `hover_surface`'s
    /// IDENTITY, never `anchor.output`'s name (it can change meanwhile). An unrelated icon changing elsewhere never moves THIS one's
    /// zone, so this stays
    /// false then — the whole point of only cancelling here, not on every redraw. Nothing
    /// tracked: never "moved".
    pub(crate) fn hover_target_moved(&self) -> bool {
        let Some((key, anchor)) = self.hover.target() else { return false };
        let Some(surface) = self.hover_surface.as_ref() else { return false };
        let Some(i) = self.index(surface) else { return true }; // the bar surface itself is gone
        let Some(columns) = self.surfaces[i].last.as_ref().map(Grid::width) else { return true };
        let grid = self.bar.grid(&self.surfaces[i].name, columns);
        hover::zone_moved(&grid, key, anchor)
    }

    /// A module's tooltip, armed or shown, is anchored to its cells: when a redraw moved them (a
    /// wider volume, a new window title) or dropped them, it goes, as a moved tray icon's does.
    /// Read from the grid just painted; nothing at all while no module is hovered.
    pub(super) fn hover_module_moved(&mut self) {
        let Some((key @ HoverRef::Module(_), anchor)) = self.hover.target() else { return };
        let Some(surface) = self.hover_surface.as_ref() else { return };
        let moved = match self.index(surface).and_then(|i| self.surfaces[i].last.as_ref()) {
            Some(grid) => hover::zone_moved(grid, key, anchor),
            None => true,
        };
        if moved {
            let c = self.hover.cancel();
            self.hover_apply(c);
        }
    }

    /// The hover timer fired: the tooltip, unless another popup or the launcher is open.
    pub(crate) fn hover_fire(app: &mut App, now: Instant) {
        app.hover_timer.fired();
        let Some((key, anchor)) = app.hover.fire(now) else { return };
        if app.popup.is_some() || app.launcher_is_open() || app.notes_is_open() {
            return;
        }
        let text = match &key {
            HoverKey::Tray(k) => app.tray.as_ref().and_then(|t| t.item(k)).and_then(|i| i.tooltip_text()).map(str::to_owned),
            // Taken now, never refreshed while shown.
            HoverKey::Module(m) => m.spec().tooltip.and_then(|f| f(&app.bar)),
        };
        // Clean and capped before it is kept (the row draws it so, and the body holds no more);
        // nothing left to read shows nothing.
        let Some(text) = hover::shown_text(text) else { return };
        // By `hover_surface`'s IDENTITY, never by
        // re-deriving the bar from `anchor.output`: up to ½ s has passed since `hover_moved` armed
        // this, time enough for `update_output` to rename it, or for the name to be briefly shared.
        let Some(surface) = app.hover_surface.clone() else { return };
        let Some(i) = position_by(&app.surfaces, |s| s.layer.wl_surface(), &surface) else { return };
        let Some(columns) = app.surfaces[i].last.as_ref().map(Grid::width) else { return };
        // Refreshed to this surface's CURRENT name: `popup_open` (through `bar_surface`) still
        // picks the bar by name, but now from a name read right now, never a stale one.
        let anchor = PopupAnchor { output: app.surfaces[i].name.clone(), ..anchor };
        // Room for the pixel frame's real extra width, not a flat two columns: a tall bar's frame
        // is wider, and a long tooltip must still fit the output.
        let e = app.surfaces[i].scale.max(1);
        let room = hover::tooltip_columns(columns, app.fonts.frame(e).extra().0, app.fonts.advance(e));
        let rows = crate::list::padded(&[hover::tooltip_row(&text, room)]);
        let qh = app.qh.clone();
        let (columns, height) = rows.cells();
        if app.popup_open(&qh, anchor, PopupBody::Tooltip(text), columns, height, Input::Tooltip) {
            app.menu.tooltip_owner = Some(key);
            app.popup_paint(rows);
            log("tooltip shown");
        }
    }
}
