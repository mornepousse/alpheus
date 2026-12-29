//! `CenterAsk`, `--center`'s request, and the shape its words must have.

pub mod then;

use then::CenterThen;

/// `--center [TAB] [--preset SLUG | --tool NAME]`: the words are only checked for their shape
/// here (`center_word_ok`); `alpheus` checks their meaning.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CenterAsk {
    pub tab: Option<String>,
    pub then: Option<CenterThen>,
}

/// A `center` word: ASCII `a-z0-9-`, 1 to 24 bytes, never starting with `-`.
pub fn center_word_ok(w: &str) -> bool {
    (1..=24).contains(&w.len())
        && w.bytes().next().is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A `center` tab: a word, or a word and a page after a `/` (`settings/notifications`), each of
/// the shape `center_word_ok`. The page rides on the tab because the wire has no field for it.
pub fn center_tab_ok(t: &str) -> bool {
    match t.split_once('/') {
        None => center_word_ok(t),
        Some((tab, page)) => center_word_ok(tab) && center_word_ok(page),
    }
}
