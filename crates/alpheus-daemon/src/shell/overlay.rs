//! What the overlays (the launcher's box, the notepad) share beyond `alpheus_paint::overlay`.
//!
//! It says why one closed, whose surface an event is, and which keyboard errors are worth a log line.
//!
//! See: docs/features/launcher.md

use smithay_client_toolkit::seat::SeatError;
use smithay_client_toolkit::seat::keyboard::KeyboardError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    Escape,
    Toggle,
    Close,
    FocusLost,
    ClickOutside,
    Activated,
    OutputGone,
    Replaced,
    Error,
}

impl CloseReason {
    /// For the log: `"launcher closed (<text>)"`.
    pub fn text(self) -> &'static str {
        match self {
            CloseReason::Escape => "escape",
            CloseReason::Toggle => "toggle",
            CloseReason::Close => "close",
            CloseReason::FocusLost => "focus lost",
            CloseReason::ClickOutside => "click outside",
            CloseReason::Activated => "activated",
            CloseReason::OutputGone => "output gone",
            CloseReason::Replaced => "replaced",
            CloseReason::Error => "error",
        }
    }
}

/// Whether a surface event belongs to an overlay (the launcher, the pad): pure past the two
/// identity checks (`is_box`, `is_scrim`), which are plain `WlSurface`
/// equality and never panic — computed by the caller BEFORE any guard runs,
/// so a panic inside overlay code can never make a bar surface's own
/// configure/scale/closed event look like "handled here, skip the bar"
/// (deciding from the guarded call's own result, `.unwrap_or(true)`, would do exactly that).
pub(crate) fn owns_surface(open: bool, is_box: bool, is_scrim: bool) -> bool {
    open && (is_box || is_scrim)
}

/// Whether a failed keyboard bind is worth a log line: `UnsupportedCapability`
/// just means the seat has no keyboard yet — `launcher_bind_keyboard` (and the pad's) is
/// retried once the capability appears (`SeatHandler`'s capability-added
/// event, wayland/app/mod.rs) — expected and routine, not worth a line every time it
/// happens. Anything else (a dead seat, a protocol error) is.
pub(crate) fn should_log_keyboard_error(e: &KeyboardError) -> bool {
    !matches!(e, KeyboardError::Seat(SeatError::UnsupportedCapability(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_reasons_have_log_texts() {
        use CloseReason::*;
        let all = [Escape, Toggle, Close, FocusLost, ClickOutside, Activated, OutputGone, Replaced, Error];
        assert_eq!(
            all.map(CloseReason::text),
            ["escape", "toggle", "close", "focus lost", "click outside", "activated", "output gone", "replaced", "error"]
        );
    }

    #[test]
    fn keyboard_errors_are_logged_except_an_unsupported_capability() {
        assert!(
            !should_log_keyboard_error(&KeyboardError::Seat(SeatError::UnsupportedCapability(
                smithay_client_toolkit::seat::Capability::Keyboard
            ))),
            "no keyboard yet: launcher_bind_keyboard retries once the capability appears, nothing to log every time"
        );
        assert!(should_log_keyboard_error(&KeyboardError::InvalidKeymap));
        assert!(should_log_keyboard_error(&KeyboardError::Seat(SeatError::DeadObject)));
    }

    /// Ownership of a surface event is
    /// decided from `open`/`is_box`/`is_scrim` alone — computed outside any
    /// guard — never from whether launcher code then panics.
    #[test]
    fn owns_surface_requires_an_open_launcher_and_a_matching_identity() {
        assert!(!owns_surface(false, true, true), "closed: never ours, whatever the identity checks say");
        assert!(owns_surface(true, true, false), "the box");
        assert!(owns_surface(true, false, true), "a scrim");
        assert!(!owns_surface(true, false, false), "open, but neither surface matches: the bar's own");
    }
}
