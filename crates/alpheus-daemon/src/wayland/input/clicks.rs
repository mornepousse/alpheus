//! The pure decisions of a press on the bar: the launcher button and a tray menu.
//!
//! A tray menu is closed by the button that opened it, and the compositor's `done` can race the
//! press that follows.
//!
//! A move out of `wayland/app/mod.rs`, kept verbatim (items now `pub(in crate::wayland)`): the ceiling of that file
//! only goes down.
//!
//! See: docs/decisions.md.

use alpheus_bar::input::button::{self, Button};
use alpheus_bar::input::popup_pointer::PopupPointer;
use alpheus_bar::input::wheel::Wheel;
use alpheus_sources::session::tray::item_key::ItemKey;
use alpheus_vocab::popup::module_popup::ModulePopup;
use smithay_client_toolkit::seat::pointer::PointerEventKind;
use std::time::{Duration, Instant};

/// What a press on the bar does, decided purely (tested without Wayland):
/// the launcher button toggles the launcher, UNLESS this very press just
/// closed it as a click outside (`pointer_frame` closes before calling
/// `click`) — then it is swallowed instead of reopening it. Anywhere else,
/// the bar's own action (`actions::click::click`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::wayland) enum ClickDecision {
    ToggleLauncher,
    Nothing,
    RunBarAction,
}

/// A compositor may deliver `xdg_
/// popup.done` (closing the popup: `PopupClose::Dismissed`) before the press that follows it reaches
/// the bar — by then `closes_own_menu` sees no menu open at all and would let this very press
/// reopen what it just closed. `record` (the icon whose menu this was, the button that opened it,
/// and when it closed) makes that press still only-closing: the same icon, a button `closes_own_
/// menu` would also have accepted (its own opening button, or a right click), within `
/// RECENT_CLOSE_WINDOW` of the close.
pub(in crate::wayland) const RECENT_CLOSE_WINDOW: Duration = Duration::from_millis(300);

pub(in crate::wayland) fn decide_click(toggles_launcher: bool, launcher_was_open: bool) -> ClickDecision {
    match (toggles_launcher, launcher_was_open) {
        (true, false) => ClickDecision::ToggleLauncher,
        (true, true) => ClickDecision::Nothing,
        (false, _) => ClickDecision::RunBarAction,
    }
}

/// 2026-10-05, generalised 2026-10-06: a click on the icon whose menu is shown, with the button
/// that opened it, only closes that menu and does nothing else; a right click always closes it,
/// whatever opened it — the press that closed it never reopens it (like `decide_click`
/// for the launcher). Steam's menu, opened by a left click (a failed Activate, no `Menu` of its
/// own on the press), is closed the same way: the same left click again, no new Activate, no
/// flicker. See docs/decisions.md, "A tray menu is closed by the button that opened it, or by any
/// right click".
pub(in crate::wayland) fn closes_own_menu(
    menu_shown_for: Option<&ItemKey>,
    pressed_icon: Option<&ItemKey>,
    b: Option<Button>,
    opened_by: Option<Button>,
) -> bool {
    menu_shown_for.is_some() && menu_shown_for == pressed_icon && b.is_some() && (b == Some(Button::Right) || b == opened_by)
}

pub(in crate::wayland) fn closed_recently(
    record: Option<&(ItemKey, Button, Instant)>,
    pressed_icon: Option<&ItemKey>,
    b: Option<Button>,
    now: Instant,
) -> bool {
    let Some((key, opened_by, at)) = record else { return false };
    b.is_some()
        && pressed_icon == Some(key)
        && (b == Some(Button::Right) || b == Some(*opened_by))
        && now.duration_since(*at) < RECENT_CLOSE_WINDOW
}

/// The module popups' version of the race above. `record` holds the popup a compositor `done` closed,
/// and when. A press that would toggle that same popup within `RECENT_CLOSE_WINDOW` only closes
/// (returns true: do not reopen). Any press, this one included, consumes the record.
pub(crate) fn closed_by_done(record: &mut Option<(ModulePopup, Instant)>, pressed: Option<ModulePopup>, now: Instant) -> bool {
    match (record.take(), pressed) {
        (Some((closed, at)), Some(p)) => closed == p && now.duration_since(at) < RECENT_CLOSE_WINDOW,
        _ => false,
    }
}

/// A pointer event as the popup sees it; the wheel goes through the bar's `Wheel` (notches).
pub(in crate::wayland) fn popup_pointer_kind(wheel: &mut Wheel, kind: &PointerEventKind) -> Option<PopupPointer> {
    match kind {
        PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => Some(PopupPointer::Motion),
        PointerEventKind::Leave { .. } => Some(PopupPointer::Leave),
        PointerEventKind::Press { button, .. } => button::button(*button).map(PopupPointer::Press),
        PointerEventKind::Axis { vertical, .. } => {
            let step = wheel.add(vertical.absolute, vertical.discrete, vertical.value120);
            if vertical.stop {
                wheel.stop();
            }
            match step {
                Some(Button::WheelUp) => Some(PopupPointer::Scroll(-1)),
                Some(Button::WheelDown) => Some(PopupPointer::Scroll(1)),
                _ => None,
            }
        }
        _ => None,
    }
}
