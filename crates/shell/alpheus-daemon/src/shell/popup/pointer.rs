//! The pointer on an open popup: each body's answer to a motion, a press or a wheel turn.

use super::*;
use alpheus_bar::input::popup_pointer::PopupPointer;

impl App {
    /// The pointer on the popup, at `cell` (column, row) of its rows; None: in the frame's margin,
    /// where no cell is.
    pub(crate) fn popup_pointer(&mut self, cell: Option<(u16, u16)>, kind: PopupPointer) {
        let Some(body) = self.popup.body() else { return };
        match body {
            // One entry per row: the column never matters.
            PopupBody::Menu(_) => {
                let content = cell.map(|(_, row)| row);
                let action = match (kind, content) {
                    (PopupPointer::Motion, Some(r)) => self.menu_with(|m, l| m.hover(r, l)),
                    (PopupPointer::Press(Button::Left), Some(r)) => self.menu_with(|m, l| m.press(r, l)),
                    (PopupPointer::Scroll(steps), _) => self.menu_with(|m, l| m.scroll(steps, l)),
                    _ => MenuAction::Nothing,
                };
                // The popup's OWN last press, never the
                // bar's `last_press` — that one is the click that asked the popup to open (a
                // right click, say), not necessarily the one running an entry inside it.
                self.menu_action(action, self.popup.press_time());
            }
            // A press on the tooltip dismisses it (nothing in it is clickable).
            PopupBody::Tooltip(_) => {
                if let PopupPointer::Press(_) = kind {
                    self.popup_close(PopupClose::HoverEnded);
                }
            }
            PopupBody::Calendar => {
                let out = self.calendar.pointer(cell, kind);
                self.popup.calendar_out(out);
            }
            PopupBody::Media => {
                let action = self.media.pointer(self.bus.media().map(|m| m.players()), cell, kind);
                self.media_action(action);
            }
            PopupBody::Panel(_) => self.panel_pointer(cell, kind),
            PopupBody::Quick(_) => {
                let out = self.quick_pointer(cell, kind);
                self.map_quick(out);
            }
            PopupBody::Power => {
                let action = self.power.pointer(cell, kind, Instant::now());
                self.power_action(action);
            }
            PopupBody::Privacy => {}
            PopupBody::Resources => {
                let action = self.resources.pointer(cell, kind, &self.bar.config.resources);
                self.resources_action(action);
            }
            PopupBody::Timer => {
                let action = self.timer.pointer(cell, kind);
                self.timer_action(action);
            }
        }
    }
}
