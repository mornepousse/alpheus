//! What a pad keeps across a close and checks at the next open: the text a failed save leaves, the
//! file as the pad last saw it, and the flags a save sets. Pure: no clock, no surface.
//!
//! Never: write a file, or log the text.
//! See: docs/features/notes.md

use crate::features::notes::model::Notes;
use crate::features::notes::store::Loaded;
use alpheus_base::log::write as log;

/// What a failed close keeps (I2, I-1): the text, and the file as it was when the pad last loaded
/// or saved it, so a later open can tell the file moved on.
pub(super) struct Kept {
    pub(super) text: String,
    pub(super) seen: Fingerprint,
    /// The file number of the tab it belongs to.
    pub(super) number: u8,
}

/// A tab's file as the pad last saw it: device, inode, mtime (s, ns) and size, or absent. A
/// symlink is not followed (the file is refused then, and never written).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Fingerprint(pub(super) Option<(u64, u64, i64, i64, u64)>);

impl Fingerprint {
    pub(super) fn of(state_dir: &std::path::Path, file: &str) -> Fingerprint {
        use std::os::unix::fs::MetadataExt;
        match std::fs::symlink_metadata(state_dir.join(file)) {
            Ok(m) => Fingerprint(Some((m.dev(), m.ino(), m.mtime(), m.mtime_nsec(), m.size()))),
            // Absent, or unreadable: a file that later appears, or is readable, differs.
            Err(_) => Fingerprint(None),
        }
    }
}

/// The help row's words when the kept text is not opened: fixed, never the text.
pub(super) const KEPT_DROPPED: &str = "earlier unsaved text not written: the file changed";

/// Whether the pad has something to write: edited, and not read only (a refused file is never
/// overwritten).
pub(super) fn wants_save(model: &Notes) -> bool {
    model.dirty && model.read_only.is_none()
}

/// The flags after a save: written → `saved`; failed → `not saved`, still edited, so the next
/// autosave or the close (shutdown included) tries again.
pub(super) fn after_save(model: &mut Notes, result: &std::io::Result<()>) {
    match result {
        Ok(()) => {
            model.dirty = false;
            model.save_failed = false;
        }
        Err(_) => model.save_failed = true,
    }
}

/// The pad an open shows: the text a failed close kept (`not saved`, still edited, so the next
/// close or edit writes it) when the file is still as the pad last saw it (`now`); if the file
/// changed meanwhile, the file as `load` reads it (a refused one read only) and the kept text is
/// dropped unwritten, with a help-row message: the file on disk wins (I-1). Else the file.
/// A kept text belongs to its own tab: of another `number` it is ignored.
pub(super) fn opening_model(kept: Option<&Kept>, number: u8, now: Fingerprint, file: &str, load: impl FnOnce() -> Loaded) -> Notes {
    let kept = kept.filter(|k| k.number == number);
    let stale = kept.is_some_and(|k| k.seen != now);
    if let Some(k) = kept.filter(|k| k.seen == now) {
        let mut model = Notes::new_for(k.text.clone(), None, file);
        model.dirty = true;
        model.save_failed = true;
        return model;
    }
    let mut model = match load() {
        Loaded::Text(t) => Notes::new_for(t, None, file),
        Loaded::Refused(r, shown) => {
            log(&format!("notes: read only ({})", r.word()));
            Notes::new_for(shown, Some(r), file)
        }
    };
    if stale {
        log("notes: kept edit dropped (the file changed)");
        model.show_message(KEPT_DROPPED.to_string());
    }
    model
}

/// What a close keeps after its save: the text when it is still to be written (the save failed).
pub(super) fn kept_after_close(model: &Notes, seen: Fingerprint, number: u8) -> Option<Kept> {
    wants_save(model).then(|| Kept { text: model.pad.text().to_string(), seen, number })
}
