//! The keys of a card: what a key is, what it means on each kind of card, and when Enter is held back.

use std::time::{Duration, Instant};

use smithay_client_toolkit::seat::keyboard::Keysym;

use super::body_kind::BodyKind;
use crate::input::action::Action;
use crate::input::field::Field;
use crate::input::key::Key;

/// How long a confirmation card must have had the keyboard before its Enter answers (the power
/// menu's `CONFIRM_AFTER`, docs/decisions.md): the Enter of a command typed in another window,
/// landing as the card takes the keyboard, must not allow what the card asks.
pub const ARM_DELAY: Duration = Duration::from_millis(400);

/// Zeroes our copy of what a key typed once it is read. sctk built it and keeps its own copy until
/// the next key (decisions.md, "The typed text passes through sctk"): this wipes ours only.
pub(super) fn wipe_text(text: &mut Option<String>) {
    if let Some(s) = text {
        // SAFETY: zero bytes are valid UTF-8, so the String stays well formed.
        crate::secret::wipe_bytes(unsafe { s.as_bytes_mut() });
    }
}

/// What a key means to the card: Return and keypad Enter, Escape, Tab (and Shift-Tab), BackSpace,
/// Ctrl+U (the control character U+0015), else the first character it typed.
pub fn key_of(sym: Keysym, utf8: Option<&str>) -> Option<Key> {
    match sym {
        Keysym::Return | Keysym::KP_Enter => Some(Key::Enter),
        Keysym::Escape => Some(Key::Escape),
        Keysym::Tab | Keysym::ISO_Left_Tab => Some(Key::Tab),
        Keysym::BackSpace => Some(Key::Backspace),
        _ if utf8.is_some_and(|t| t.starts_with('\u{15}')) => Some(Key::ClearLine),
        _ => utf8.and_then(|t| t.chars().next()).map(Key::Text),
    }
}

/// What `key` means on a card of `kind`: a confirmation answers Enter and Escape and takes nothing
/// else (no text reaches the buffer); a picture card closes on Enter, Escape and `q`; a field card
/// hands it to the field.
pub fn action_of(kind: BodyKind, key: Key, field: &mut Field, users: usize) -> Action {
    match (kind, key) {
        (BodyKind::Confirm | BodyKind::Picture, Key::Enter) => Action::Submit,
        (BodyKind::Confirm | BodyKind::Picture, Key::Escape) | (BodyKind::Picture, Key::Text('q')) => Action::Cancel,
        (BodyKind::Confirm | BodyKind::Picture, _) => Action::None,
        (BodyKind::Field, key) => field.key(key, users),
    }
}

/// Whether `key` is held back: on a confirmation card Enter answers only as a fresh press (never a
/// repeat, which may belong to a press begun inside the delay) at least `ARM_DELAY` after the card
/// took the keyboard (`since`). Escape and the other cards are never held back.
pub(super) fn held_back(kind: BodyKind, key: &Key, repeat: bool, since: Option<Instant>, now: Instant) -> bool {
    kind == BodyKind::Confirm && matches!(key, Key::Enter) && (repeat || since.is_none_or(|t| now.saturating_duration_since(t) < ARM_DELAY))
}
