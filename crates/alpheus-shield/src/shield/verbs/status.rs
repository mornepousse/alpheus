//! What `shield status` prints: the state, and the blocked devices while it is on.

use crate::shield::state::reason::Reason;
use crate::shield::usb;
use crate::shield::usb::Parsed;
use alpheus_common::launcher_ipc::limits::MAX_SHIELD_BODY;
use std::fmt::Write as _;

/// What `alpheus-launch --shield status` prints.
///
/// The devices are listed only while the mode is on (`status` reads the list only
/// while on, and when `blocked` is set).
pub fn status_text(state: Option<bool>, listing: Option<Result<&Parsed, Reason>>) -> String {
    let head = match state {
        Some(true) => "Shield: on",
        Some(false) => "Shield: off",
        None => return "Shield: unknown".into(),
    };
    let mut out = head.to_string();
    if state != Some(true) {
        return out;
    }
    match listing {
        None => {}
        Some(Err(why)) => _ = write!(out, "\nBlocked USB devices: cannot list ({})", why.text()),
        Some(Ok(parsed)) if parsed.devices.is_empty() => out.push_str("\nBlocked USB devices: none"),
        Some(Ok(parsed)) => {
            // The reply has a cap (`MAX_SHIELD_BODY`, the client refuses more): lines that would pass
            // it, keeping room for the cut's own line, are left out and counted.
            const MORE_ROOM: usize = 32;

            out.push_str("\nBlocked USB devices:");
            for (i, device) in parsed.devices.iter().enumerate() {
                let line = format!("\n  {}", usb::picker_line(device));
                if out.len() + line.len() + MORE_ROOM > MAX_SHIELD_BODY {
                    let _ = write!(out, "\n  \u{2026} {} more", parsed.devices.len() - i);
                    break;
                }
                out.push_str(&line);
            }
        }
    }
    out
}
