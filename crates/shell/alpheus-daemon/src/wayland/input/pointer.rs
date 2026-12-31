//! The pointer on the bar and on its popups: presses, the wheel and the hover (tooltips).
//!
//! Never: run anything from here but through `click`, which keeps to the allowlist.
//! See: docs/features/bar.md.

use crate::features::tray::{HoverChange, HoverKey, HoverRef};
use crate::shell::overlay::CloseReason;
use crate::shell::popup::input::Input;
use crate::shell::popup::popup_body::PopupBody;
use crate::shell::popup::popup_close::PopupClose;
use alpheus_bar::input::button::{self};
use alpheus_bar::input::wheel::{self};
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::paint::{self};
use alpheus_vocab::popup::anchor::Anchor as PopupAnchor;
use smithay_client_toolkit::reexports::client::protocol::wl_pointer;
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::seat::pointer::{AxisScroll, CursorIcon, PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::shell::WaylandSurface;
use std::time::Instant;

use crate::features::captures::crosshair;
use crate::shell::host::ask::OpenAsk;
use crate::shell::host::popup_ask::PopupAsk;
use crate::wayland::app::App;
use crate::wayland::find::{bar_index, position_by};
use crate::wayland::input::clicks::{closed_recently, closes_own_menu, popup_pointer_kind};
use crate::wayland::surface_id::SurfaceId;
use alpheus_base::log::write as log;
use alpheus_vocab::popup::popup_kind::PopupKind;

impl PointerHandler for App {
    fn pointer_frame(&mut self, conn: &Connection, qh: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for ev in events {
            // Ownership decided first, outside any guard (`surface_id`): a panic inside an owner consumes
            // its own event, never a bar's.
            let Some(id) = self.surface_id(&ev.surface) else { continue };
            match id {
                SurfaceId::Launcher => {
                    let out = self.launcher_guarded("pointer", |app| app.launcher_pointer(conn, ev));
                    if let Some(out) = out {
                        self.map_launcher(out);
                    }
                    continue;
                }
                SurfaceId::Notes => {
                    self.notes_guarded("pointer", |app| app.notes_pointer(conn, ev));
                    continue;
                }
                SurfaceId::Select => {
                    self.select_guarded("pointer", |app| {
                        crosshair(app.pointer.as_ref(), conn, &ev.kind);
                        app.select.pointer(&ev.kind, ev.position, &mut app.fonts, &app.roles, app.bar.config.height)
                    });
                    continue;
                }
                SurfaceId::Pick => {
                    self.pick_guarded("pointer", |app| {
                        crosshair(app.pointer.as_ref(), conn, &ev.kind);
                        app.pick.pointer(&ev.kind, ev.position, &mut app.fonts, &app.roles, app.bar.config.height)
                    });
                    continue;
                }
                SurfaceId::Wallpaper => continue, // no input region
                SurfaceId::Bubbles => {
                    self.bubbles_pointer(conn, ev);
                    continue;
                }
                SurfaceId::Osd => {
                    // Its input region is empty: an event here is a bug, never the bar's.
                    log("osd: a pointer event reached the pill");
                    continue;
                }
                SurfaceId::Popup => {
                    popup_surface_pointer(self, conn, ev);
                    continue;
                }
                SurfaceId::Bar(_) => {}
            }
            let Some((i, ev)) = self.bar_pointer(&ev.surface, ev) else { continue };
            bar_event(self, conn, qh, i, &ev);
        }
    }
}

/// A pointer event on bar `i` (`ev` is the band-relative event).
fn bar_event(app: &mut App, conn: &Connection, qh: &QueueHandle<App>, i: usize, ev: &PointerEvent) {
    match &ev.kind {
        PointerEventKind::Enter { .. } => {
            if let Some(p) = &app.pointer {
                let _ = p.set_cursor(conn, CursorIcon::Default);
            }
            app.hover_moved(i, ev.position.0);
        }
        PointerEventKind::Motion { .. } => app.hover_moved(i, ev.position.0),
        PointerEventKind::Press { button, serial, time } => {
            bar_press(app, qh, i, ev, *button, *serial, *time);
        }
        PointerEventKind::Axis { horizontal, vertical, .. } => bar_axis(app, qh, i, ev, horizontal, vertical),
        PointerEventKind::Leave { .. } => {
            app.wheel.stop();
            app.hwheel.stop();
            let c = app.hover.cancel();
            app.hover_apply(c);
        }
        _ => {}
    }
}

/// A pointer event on the popup's own surface.
fn popup_surface_pointer(app: &mut App, conn: &Connection, ev: &PointerEvent) {
    if let (PointerEventKind::Enter { .. }, Some(p)) = (&ev.kind, &app.pointer) {
        let _ = p.set_cursor(conn, CursorIcon::Default);
    }
    // THIS press's own time — never the bar's
    // `last_press`, the click that asked the popup to open — so a mouse click running
    // a menu entry sends dbusmenu's `Event` with the click's own timestamp.
    if let PointerEventKind::Press { time, .. } = &ev.kind {
        app.popup.set_press_time(*time);
    }
    // The popup's OWN wheel accumulator, never the bar's
    // `app.wheel`: a notch half-scrolled on the bar must not carry into a menu, or
    // the other way around.
    let kind = app.popup.wheel_mut().and_then(|wheel| popup_pointer_kind(wheel, &ev.kind));
    if let Some(kind) = kind {
        let (popups, mut ctx) = crate::shell::popup::popups::Popups::split(app);
        if let Some(cell) = popups.cell_at(&ev.surface, ev.position, &mut ctx) {
            app.popup_pointer(cell, kind);
        }
    }
}

/// A press on the bar closes the launcher and the notepad (a click outside them); tells whether the launcher was open.
fn close_launcher_and_notes(app: &mut App) -> bool {
    // A click on the bar while the launcher is open is a click
    // outside it: close first, then the bar's own action — but
    // the same press must not then reopen it through the
    // launcher button (`click`'s `launcher_was_open`).
    let launcher_was_open = app.launcher_is_open();
    if launcher_was_open {
        app.launcher_guarded("click outside", |app| app.launcher_close(CloseReason::ClickOutside));
    }
    // The quick notepad too: a click on the bar is a click outside it. The launcher
    // button then opens the launcher (opening one closes the other): only the
    // launcher's own close swallows its button.
    if app.notes_is_open() {
        app.notes_guarded("click outside", |app| app.notes_close(CloseReason::ClickOutside));
    }
    launcher_was_open
}

/// A button press on bar `i` (`ev` is the band-relative event).
fn bar_press(app: &mut App, qh: &QueueHandle<App>, i: usize, ev: &PointerEvent, button: u32, serial: u32, time: u32) {
    app.last_press = Some((serial, time, ev.position));
    let c = app.hover.cancel();
    app.hover_apply(c);
    let launcher_was_open = close_launcher_and_notes(app);
    let pressed_icon = app.tray_key_at(i, ev.position.0);
    // A press that hits no icon drops
    // `menu.last_icon` — a failed Activate answered late, for whatever icon was
    // pressed before this one, must not open a menu once the user has pressed
    // elsewhere on the bar meanwhile.
    if pressed_icon.is_none() {
        app.menu.last_icon = None;
    }
    let b = button::button(button);
    let menu_shown_for = match app.popup.body() {
        Some(PopupBody::Menu(_)) => app.menu.target.as_ref().map(|(k, _)| k),
        _ => None,
    };
    let only_closes = closes_own_menu(menu_shown_for, pressed_icon.as_ref(), b, app.menu.opened_by)
        || closed_recently(app.menu.recently_closed.as_ref(), pressed_icon.as_ref(), b, Instant::now());
    // A press on the bar is delivered to it even while one of its popups grabs
    // the pointer (same client): it is a click outside that popup —
    // except a module popup's own second click: its toggle closes it.
    let pressed_popup = b.and_then(|b| app.module_popup_at(i, ev.position.0, b)).map(|(p, _, _)| p);
    let toggles_own_popup = pressed_popup.is_some() && pressed_popup == app.popup.body().and_then(PopupBody::module_popup);
    if app.popup.is_open() {
        // Where the compositor delivered it: a press meant for the popup but handed
        // to the bar (seen on Hyprland) shows here, at a row below the bar's own.
        log(&format!("popup: press on the bar at ({:.0}, {:.0})", ev.position.0, ev.position.1));
        if !toggles_own_popup {
            app.popup_close(PopupClose::OutsideClick);
        }
    }
    // A menu asked for but not shown yet dies with any press on the bar (a menu
    // shown has just ended with its popup).
    if app.menu.target.is_some() {
        app.menu_end();
    }
    // Consumed by a matching press, and just as irrelevant to any
    // other one — never reused by a later, unrelated press. Cleared AFTER the
    // close above: a close this press performs itself needs no record (only a
    // compositor `done` arriving ahead of the press does), else a quick reopen
    // on the same icon would be swallowed.
    app.menu.recently_closed = None;
    let popup_only_closes = app.popup.only_closes(pressed_popup, Instant::now());
    if only_closes || popup_only_closes {
        return; // the menu's own icon: closed, never reopened (docs/decisions.md)
    }
    if let Some(b) = b
        && !app.tray_gesture_at(i, ev.position, wheel::tray_gesture(b), b)
    {
        app.click(qh, i, ev.position.0, b, launcher_was_open);
    }
}

/// A wheel event over bar `i`.
fn bar_axis(app: &mut App, qh: &QueueHandle<App>, i: usize, ev: &PointerEvent, horizontal: &AxisScroll, vertical: &AxisScroll) {
    if let Some(b) = app.wheel.add(vertical.absolute, vertical.discrete, vertical.value120)
        && !app.tray_gesture_at(i, ev.position, wheel::tray_gesture(b), b)
    {
        app.click(qh, i, ev.position.0, b, false);
    }
    // The horizontal axis only scrolls tray icons.
    let h = app.hwheel.add(horizontal.absolute, horizontal.discrete, horizontal.value120);
    if let (Some(b), Some(g)) = (h, h.and_then(wheel::tray_horizontal)) {
        app.tray_gesture_at(i, ev.position, g, b);
    }
    // End of gesture (notched wheel released, touchpad
    // lifted): nothing to carry over to the next gesture.
    if vertical.stop {
        app.wheel.stop();
    }
    if horizontal.stop {
        app.hwheel.stop();
    }
}

impl App {
    /// The pointer moved on bar `i` at `x`: over a tray icon or a module with a tooltip, the
    /// tooltip's timer (only with tooltips on, and never while a grabbing popup or the launcher is
    /// open: no tooltip could show then).
    fn hover_moved(&mut self, i: usize, x: f64) {
        let busy = self.popup.grabbing() || self.launcher_is_open() || self.notes_is_open();
        let tooltips = self.bar.config.tooltips && !busy;
        let e = self.surfaces[i].scale;
        let column = paint::painter::column_under(x, e, self.fonts.advance(e));
        // Borrowed from `self.surfaces[i]`: resting on the same
        // zone allocates nothing, `Hover::moved` only clones the key and the output name on Arm.
        let found = self.surfaces[i].last.as_ref().and_then(|g| crate::features::tray::over(tooltips, g, column));
        let c = self.hover.moved(found, &self.surfaces[i].name, Instant::now());
        if matches!(c, HoverChange::Arm(_)) {
            // This surface's own identity, known here precisely: `hover_fire`, run later by its timer, must find the SAME bar back
            // by this, never by re-deriving it from a name that could have changed meanwhile.
            self.hover.set_surface(self.surfaces[i].layer.wl_surface().clone());
        }
        self.hover_apply(c);
    }

    /// Arm: the timer at that instant (a tooltip shown for another icon goes); Cancel: no timer, no tooltip.
    pub(crate) fn hover_apply(&mut self, c: HoverChange) {
        let tooltip_shown = matches!(self.popup.body(), Some(PopupBody::Tooltip(_)));
        let Some(deadline) = self.hover.follow(c) else { return };
        if tooltip_shown {
            self.popup_close(PopupClose::HoverEnded);
        }
        self.hover.sync(self.loop_handle.as_ref(), deadline, App::hover_fire);
    }

    /// The tooltip's item left the tray: its tooltip goes. A module's tooltip never goes with the tray.
    pub(crate) fn tooltip_item_gone(&mut self) {
        if !matches!(self.popup.body(), Some(PopupBody::Tooltip(_))) {
            return;
        }
        // A Tooltip popup is always paired with `menu.tooltip_owner` (set together in `hover_fire`,
        // cleared together in `popup_close`). Should that ever break, the tooltip closes rather
        // than the daemon panicking. `self.tray` can be None: the session bus just closed,
        // taking every item with it.
        let tray = self.bus.conn();
        if crate::features::tray::owner_gone(self.menu.tooltip_owner.as_ref(), |key| tray.is_some_and(|t| t.item(key).is_some())) {
            self.popup_close(PopupClose::ItemGone);
        }
    }

    /// True when the icon or module `Hover` is tracking (armed, or already shown as a tooltip) lost its
    /// zone, or moved to different columns, in the grid `self.bar` would now paint for the
    /// surface it was armed on — found by the hover object's surface
    /// IDENTITY, never `anchor.output`'s name (it can change meanwhile). An unrelated icon changing elsewhere never moves THIS one's
    /// zone, so this stays
    /// false then — the whole point of only cancelling here, not on every redraw. Nothing
    /// tracked: never "moved".
    pub(crate) fn hover_target_moved(&self) -> bool {
        let Some((key, anchor)) = self.hover.target() else { return false };
        let Some(surface) = self.hover.surface() else { return false };
        let Some(i) = bar_index(&self.surfaces, surface) else { return true }; // the bar surface itself is gone
        let Some(columns) = self.surfaces[i].last.as_ref().map(Grid::width) else { return true };
        let grid = self.bar.grid(&self.surfaces[i].name, columns);
        crate::features::tray::zone_moved(&grid, key, anchor)
    }

    /// A module's tooltip, armed or shown, is anchored to its cells: when a redraw moved them (a
    /// wider volume, a new window title) or dropped them, it goes, as a moved tray icon's does.
    /// Read from the grid just painted; nothing at all while no module is hovered.
    pub(in crate::wayland) fn hover_module_moved(&mut self) {
        let Some((key @ (HoverRef::Module(_) | HoverRef::Custom(_)), anchor)) = self.hover.target() else { return };
        let Some(surface) = self.hover.surface() else { return };
        let moved = match bar_index(&self.surfaces, surface).and_then(|i| self.surfaces[i].last.as_ref()) {
            Some(grid) => crate::features::tray::zone_moved(grid, key, anchor),
            None => true,
        };
        if moved {
            let c = self.hover.cancel();
            self.hover_apply(c);
        }
    }

    /// The hover timer fired: the tooltip, unless another popup or the launcher is open.
    pub(crate) fn hover_fire(app: &mut App, now: Instant) {
        app.hover.fired();
        let Some((key, anchor)) = app.hover.fire(now) else { return };
        // An overlay shown refuses it in the host, closing nothing; a popup shown or an ask waiting
        // is not replaced by a tooltip at all.
        if app.popup.is_open() || app.popup.host().current().is_some() {
            return;
        }
        let text = match &key {
            HoverKey::Tray(k) => app.bus.conn().and_then(|t| t.item(k)).and_then(|i| i.tooltip_text()).map(str::to_owned),
            // Taken now, never refreshed while shown.
            HoverKey::Module(m) => alpheus_bar::input::tooltips::module(&app.bar, *m),
            HoverKey::Custom(id) => {
                app.bar.custom.iter().find(|s| s.id == *id).filter(|s| !s.tooltip.is_empty()).map(|s| s.tooltip.clone())
            }
        };
        // Clean and capped before it is kept (the row draws it so, and the body holds no more);
        // nothing left to read shows nothing.
        let Some(text) = crate::features::tray::shown_text(text) else { return };
        // By the hover object's surface IDENTITY, never by
        // re-deriving the bar from `anchor.output`: up to ½ s has passed since `hover_moved` armed
        // this, time enough for `update_output` to rename it, or for the name to be briefly shared.
        let Some(surface) = app.hover.surface().cloned() else { return };
        let Some(i) = position_by(&app.surfaces, |s| s.layer.wl_surface(), &surface) else { return };
        let Some(columns) = app.surfaces[i].last.as_ref().map(Grid::width) else { return };
        // Refreshed to this surface's CURRENT name: `popup_open` (through `bar_surface`) still
        // picks the bar by name, but now from a name read right now, never a stale one.
        let anchor = PopupAnchor { output: app.surfaces[i].name.clone(), ..anchor };
        // Room for the pixel frame's real extra width, not a flat two columns: a tall bar's frame
        // is wider, and a long tooltip must still fit the output.
        let e = app.surfaces[i].scale.max(1);
        let room = crate::features::tray::tooltip_columns(columns, app.fonts.frame(e).extra().0, app.fonts.advance(e));
        let rows = alpheus_bar::widgets::boxed::padded(&[crate::features::tray::tooltip_row(&text, room)]);
        let (columns, height) = rows.cells();
        let ask = PopupAsk::new(PopupKind::Tooltip, anchor, (columns, height), Input::Tooltip, PopupBody::Tooltip(text));
        app.popup.host_mut().ask_open(OpenAsk::Popup(ask.painted(rows)));
        // Paired with the popup, cleared if the host refuses it (`tooltip_refused`).
        app.menu.tooltip_owner = Some(key);
    }
}
