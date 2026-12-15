//! The one fold of the symbol search: the needle and the table text go through it, so `coeur`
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

#[cfg(test)]
mod tests {
    use super::fold;
    use unicode_normalization::char::is_combining_mark;

    #[test]
    fn fold_matches_the_spec() {
        assert_eq!(fold("cœur"), "coeur");
        assert_eq!(fold("coeur"), "coeur");
        assert_eq!(fold("COEUR"), "coeur");
        assert_eq!(fold("ÉTÉ"), "ete");
        assert_eq!(fold("straße"), "strasse");
        assert_eq!(fold("flèche droite"), "fleche droite");
        assert_eq!(fold("Æsir"), "aesir");
    }

    #[test]
    fn fold_uppercase_ligatures() {
        assert_eq!(fold("CŒUR"), "coeur");
        assert_eq!(fold("STRAẞE"), "strasse");
    }

    #[test]
    fn fold_straightens_apostrophes() {
        assert_eq!(fold("d\u{2019}œil"), "d'oeil");
        assert_eq!(fold("l\u{2018}eau"), "l'eau");
        assert_eq!(fold("l\u{2bc}eau"), "l'eau");
    }

    #[test]
    fn fold_leaves_no_combining_mark() {
        assert_eq!(fold("\u{130}"), "i");
        assert!(fold("\u{130}stanbul").chars().all(|c| !is_combining_mark(c)));
    }

    #[test]
    fn folded_text_is_unchanged() {
        for text in ["rightwards arrow", "nf md heart", "a|b c"] {
            assert_eq!(fold(text), text);
        }
    }
}
