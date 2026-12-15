//! Two answers of `launcher_outcome_inner` that need no more than the app: a history row's copy and
//! a dmenu client's reply.

use super::*;

/// A history row's Enter: the entry becomes the clipboard again; a failure shows in the box.
pub(super) fn clip_to_selection(app: &mut App, id: u64) {
    let qh = app.qh.clone();
    let result = app
        .clipboard_guarded("copy", |app| app.clipboard_copy(&qh, id))
        .unwrap_or_else(|| Err(crate::clipboard::app::NOT_AVAILABLE.into()));
    match result {
        Ok(()) => app.launcher_close(CloseReason::Activated),
        Err(m) => {
            if let Some(open) = app.launcher.as_mut() {
                open.model.show_message(m);
            }
            app.launcher_redraw();
        }
    }
}

/// The dmenu client's answer: sent, then a typed password wiped from the daemon's copy.
pub(super) fn reply_to_client(pending: Option<Pending>, reply: &mut Reply, password: bool) {
    if let Some(p) = pending {
        p.reply(reply);
    }
    if let (Reply::Chosen(text), true) = (reply, password) {
        wipe(text);
    }
}
