//! The symbol tables: one `&'static str` per set and language, in `.rodata`.
//!
//! Each is pulled in by a
//! generated wrapper (the licence notice and the sources are in its header). The line format is
//! `line.rs`'s.

mod emoji;
mod emoji_fr;
mod nerd;
#[cfg(test)]
mod tests;
mod unicode;
mod unicode_fr;

use super::set::Set;

/// The English and the French table of a set, line for line (the Nerd set has no French one).
pub(super) fn table(set: Set) -> (&'static str, &'static str) {
    match set {
        Set::Emoji => (emoji::EMOJI, emoji_fr::EMOJI_FR),
        Set::Unicode => (unicode::UNICODE, unicode_fr::UNICODE_FR),
        Set::Nerd => (nerd::NERD, ""),
    }
}
