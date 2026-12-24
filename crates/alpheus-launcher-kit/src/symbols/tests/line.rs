//! The tests of `symbols/line.rs`.

use crate::symbols::line::{at, lines, parse};

#[test]
fn parse_reads_both_widths() {
    let en = parse("👍\tthumbs up\tup|yes\t\tt").unwrap();
    assert_eq!((en.symbol, en.name, en.keywords, en.folded, en.tone), ("👍", "thumbs up", "up|yes", "", true));
    let fr = parse("👍\tpouce levé\tpouce\tpouce leve").unwrap();
    assert_eq!((fr.name, fr.keywords, fr.folded, fr.tone), ("pouce levé", "pouce", "pouce leve", false));
    assert!(!parse("😀\tgrinning face\tface\t\t").unwrap().tone);
    assert_eq!(parse("😀\tgrinning face\tface"), None);
    assert_eq!(parse("\tname\tkw\t\t"), None);
    assert_eq!(parse("a\tb\tc\td\te\tf"), None);
    // A French row CLDR does not cover.
    assert_eq!(parse("😀\t\t\t").map(|l| l.name), Some(""));
}

#[test]
fn search_prefers_the_folded_text() {
    let l = parse("→\tflèche droite\tfleche|direction\tfleche droite\t").unwrap();
    assert_eq!(l.search(), ("fleche droite", "fleche|direction"));
    let plain = parse("→\trightwards arrow\tarrow\t\t").unwrap();
    assert_eq!(plain.search(), ("rightwards arrow", "arrow"));
}

#[test]
fn at_reads_line_starts_only() {
    const T: &str = "a\tone\tx\t\t\nb\ttwo\ty\t\tt\n";
    assert_eq!(at(T, 0).map(|l| l.symbol), Some("a"));
    let second = u32::try_from(T.find("b\t").unwrap()).unwrap();
    assert_eq!(at(T, second).map(|l| l.symbol), Some("b"));
    assert_eq!(at(T, 1), None);
    // Inside a line, at a field start that would parse as a line of its own.
    assert_eq!(at(T, u32::try_from(T.find("one").unwrap()).unwrap()), None);
    assert_eq!(at(T, u32::try_from(T.len()).unwrap()), None);
    assert_eq!(at(T, u32::try_from(T.len()).unwrap() + 5), None);
    let all: Vec<u32> = lines(T).map(|(o, _)| o).collect();
    assert_eq!(all, [0, second]);
}
