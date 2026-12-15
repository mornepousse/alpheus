//! The one fold of the symbol search: the needle and the table text go through it, so `coeur`
//! finds `cœur` and `fleche` finds `flèche`. Pure: text in, text out, nothing can panic.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// NFD without the combining marks, lowercased, then `œ`, `æ` and `ß` spelled out. The lowercase
/// comes before the spelling so that `Œ`, `Æ` and `ẞ` are caught too. The result never has more
/// than twice the characters of `text`.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase) {
        match c {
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
    fn folded_text_is_unchanged() {
        for text in ["rightwards arrow", "nf md heart", "a|b c"] {
            assert_eq!(fold(text), text);
        }
    }
}
