//! The tests of `symbols/fold.rs`.

use crate::symbols::fold::fold;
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
