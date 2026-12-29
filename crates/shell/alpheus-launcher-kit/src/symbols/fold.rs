//! The one fold of the symbol search, for the needle and the table text alike.
//!
//! Both go through it, so `coeur`
//! finds `cœur` and `fleche` finds `flèche`. Pure: text in, text out, nothing can panic.

use unicode_normalization::UnicodeNormalization;

use unicode_normalization::char::is_combining_mark;

/// NFD lowercased, then without the combining marks (a lowercase can leave one, as `İ` does), with
/// `œ`, `æ` and `ß` spelled out and the curly apostrophes made straight. The lowercase comes before
/// the spelling so that `Œ`, `Æ` and `ẞ` are caught too. The result never has more than three
/// times the characters of `text` (a Hangul syllable is up to three jamo).
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.nfd().flat_map(char::to_lowercase).filter(|c| !is_combining_mark(*c)) {
        match c {
            '\u{2019}' | '\u{2018}' | '\u{2bc}' => out.push('\''),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            'ß' => out.push_str("ss"),
            c => out.push(c),
        }
    }
    out
}
