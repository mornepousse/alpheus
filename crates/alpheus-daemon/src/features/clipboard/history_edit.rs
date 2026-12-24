//! What the launcher's edits and the CLI's verb do to the history itself: ids and replies only.

use crate::features::clipboard::app::{NOT_AVAILABLE, availability};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_launcher::state::ClipEdit;
use alpheus_launcher_kit::clipboard::history::History;

/// The launcher's edit applied to the real history: ids only. Whether the history was cleared.
pub(super) fn apply_edit(history: &mut History, edit: &ClipEdit) -> bool {
    match edit {
        ClipEdit::Pin(id) => {
            // The model refused an eleventh pin itself; a row gone meanwhile changes nothing.
            let _ = history.toggle_pin(*id);
            false
        }
        ClipEdit::Delete(id) => {
            history.delete(*id);
            false
        }
        ClipEdit::Clear => {
            history.clear();
            true
        }
    }
}

/// Enter on entry `id`: `own` makes its text the selection; only a copy that succeeded moves the
/// entry to the front (a failed one must not reorder the history).
pub(super) fn copy_entry(history: &mut History, id: u64, own: impl FnOnce(&str) -> bool) -> Result<(), String> {
    let Some(text) = history.text_of(id) else { return Err("the entry is gone".into()) };
    if !own(text) {
        return Err(NOT_AVAILABLE.into());
    }
    history.touch(id);
    Ok(())
}

/// The answer to a verb, and whether the history was cleared (the caller logs it, one fixed line).
/// `history` is None when nothing is bound.
pub(super) fn verb_reply(enabled: bool, history: Option<&mut History>, request: &Request) -> (Reply, bool) {
    if let Err(why) = availability(enabled, history.is_some()) {
        return (Reply::Error(why.into()), false);
    }
    match (request, history) {
        (Request::ClipboardClear, Some(history)) => {
            history.clear();
            (Reply::Done, true)
        }
        _ => (Reply::Error("not a clipboard request".into()), false),
    }
}
