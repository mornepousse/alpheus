//! `Composing`, whether a compose sequence may be half typed.

use xkeysym::Keysym;

/// Whether SCTK's compose state may hold a half-typed sequence: a press gave no text while the
/// state waits for more. SCTK answers `None` only for an ignored key (a modifier, skipped here), a
/// sequence in progress or a cancelled one; a key outside any sequence always gives `Some`, even
/// `Some("")` for Left. So no list of dead keys is needed: it also covers a user's `~/.XCompose`. SCTK never resets that state and gives no way to read or reset it, so
/// the launcher's open drops the kept keyboard when this is set (`launcher_keyboard_acquire`): a
/// fresh one starts with an empty state. A cancelled sequence leaves it set until the next text:
/// a needless rebind at worst, never a missed one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Composing(bool);

impl Composing {
    /// A key press: `utf8` is what SCTK's compose state answered (None while it waits for more).
    pub fn pressed(&mut self, sym: Keysym, utf8: Option<&str>) {
        let raw = sym.raw();
        // A modifier is ignored by the compose state: it neither starts nor ends a sequence.
        if matches!(raw, 0xfe01..=0xfe13 | 0xff7e..=0xff7f | 0xffe1..=0xffee) {
            return;
        }
        self.0 = utf8.is_none();
    }

    /// Whether a sequence may be pending, cleared: asked once per open.
    pub fn take(&mut self) -> bool {
        std::mem::take(&mut self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xkeysym::key;

    fn sym(raw: u32) -> Keysym {
        Keysym::new(raw)
    }

    #[test]
    fn a_dead_key_without_text_leaves_a_sequence_pending_until_text_comes() {
        let mut c = Composing::default();
        c.pressed(sym(key::dead_acute), None);
        c.pressed(sym(key::Shift_L), None); // a modifier changes nothing
        assert_eq!(c, Composing(true));
        c.pressed(sym(key::e), Some("\u{e9}")); // the sequence completed
        assert!(!c.take());
        c.pressed(sym(key::Multi_key), None);
        c.pressed(sym(key::o), None); // a three-key sequence goes on
        assert!(c.take());
        assert!(!c.take(), "taken once");
    }

    #[test]
    fn plain_keys_never_start_a_sequence() {
        let mut c = Composing::default();
        c.pressed(sym(key::e), Some("e"));
        c.pressed(sym(key::Left), Some("")); // what SCTK sends for a key without text
        c.pressed(sym(key::Shift_L), None);
        assert!(!c.take());
    }

    #[test]
    fn a_dead_key_outside_the_old_range_still_starts_a_sequence() {
        let mut c = Composing::default();
        c.pressed(sym(0xfe90), None); // dead_lowline
        assert!(c.take());
    }
}
