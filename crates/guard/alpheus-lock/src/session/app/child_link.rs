//! How the lock talks to its authentication child: decoding a reply, sending an attempt, losing it.

use super::*;

/// What one byte from the child gives: its verdict once whole, and whether the child spoke garbage
/// (its decoder is poisoned, nothing more can be trusted from it): the session then drops it.
pub(super) fn feed(decoder: &mut Decoder, byte: u8) -> (Option<Verdict>, bool) {
    let verdict = decoder.push(byte);
    (verdict, decoder.poisoned())
}

/// A send error that leaves the child as it was: only `InvalidInput`, raised before any byte is
/// written. Every other error may have left a partial frame on a live child, which is dropped.
pub(super) fn child_kept(kind: ErrorKind) -> bool {
    kind == ErrorKind::InvalidInput
}

/// A failed send: the attempt is wiped either way, whatever the child's fate.
/// Returns whether the child stays (`child_kept`), in which case the field says "unavailable".
pub(super) fn send_failed(field: &mut Field, kind: ErrorKind, now: Instant) -> bool {
    if child_kept(kind) {
        field.unsent(now);
        true
    } else {
        field.wipe();
        false
    }
}

impl App {
    /// The child in use died (EOF on its socket).
    pub(super) fn child_lost(&mut self) {
        let spare = self.children.lost();
        if spare {
            log("authentication child lost: the spare takes over");
            self.watch_link();
        } else {
            log("authentication unavailable: no child left; the session stays locked");
        }
        // The attempt in flight died with its child; with no child left nothing can answer.
        if self.field.checking() || !spare {
            self.field.unavailable();
        }
        self.deadline_sync();
        self.repaint_field();
    }

    /// Enter: the typed password to the child in use (one attempt in flight at most).
    pub(super) fn submit(&mut self) {
        match self.children.submit(self.field.secret(), Instant::now()) {
            Ok(()) => {
                self.field.submitted();
                log("checking a password");
            }
            Err(e) => {
                if send_failed(&mut self.field, e.kind(), Instant::now()) {
                    // Nothing was written: the attempt was never checked, the child stays.
                    log("authentication child: the attempt could not be sent");
                } else {
                    // Dead, or a partial frame may be on it: drop its watch from here (not inside
                    // its callback) and lose it (killed); the spare takes over.
                    if let Some(token) = self.link_token.take() {
                        self.handle.remove(token);
                    }
                    if !self.children.is_empty() {
                        self.child_lost();
                    }
                }
            }
        }
        self.deadline_sync();
        self.repaint_field();
    }
}
