//! The answer to a waiting client when the launcher closes without a choice.

use super::*;

/// A waiting dmenu client's answer when the launcher closes without a
/// choice: Cancelled (the script sees Esc, exit 1), or Error when the
/// launcher itself failed.
pub(crate) fn reply_on_close(reply: Option<Pending>, reason: CloseReason) {
    let Some(p) = reply else { return };
    let r = match reason {
        CloseReason::Error => Reply::Error("the launcher failed (see the daemon's log)".to_string()),
        _ => Reply::Cancelled,
    };
    p.reply(&r);
}
