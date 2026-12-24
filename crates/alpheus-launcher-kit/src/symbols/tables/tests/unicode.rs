//! The Unicode symbol tables: their generator and their checks.

use super::pinned::pinned;
use super::shared::{CLDR_COPYRIGHT, Cldr, Source, UNICODE_COPYRIGHT, check_folded_lines, parsed, table_line, wrapper, write};
use crate::symbols::line::Line;
use crate::symbols::lookup::rows;
use crate::symbols::set::Set;
use std::collections::{BTreeMap, HashSet};

const DATA_URL: &str = "https://www.unicode.org/Public/16.0.0/ucd/UnicodeData.txt";

/// The everyday set's code points (the spec's list): General Punctuation, Superscripts and
/// Subscripts and Currency Symbols (U+2000-20CF), Letterlike Symbols to Mathematical Operators
/// (U+2100-22FF), Box Drawing to Dingbats (U+2500-27BF), Greek and Coptic, and Latin-1's symbols
/// (U+00A1-00BF, `×`, `÷`).
const RANGES: &[(u32, u32)] =
    &[(0xA1, 0xBF), (0xD7, 0xD7), (0xF7, 0xF7), (0x370, 0x3FF), (0x2000, 0x20CF), (0x2100, 0x22FF), (0x2500, 0x27BF)];

/// General categories left out (decision 8): a lone control or format character (a bidi override,
/// the soft hyphen), line or paragraph separator, unassigned, private-use or surrogate code point,
/// or combining mark is neither drawable nor searchable. The spaces (`Zs`) stay: they are rows.
const LEFT_OUT: &[&str] = &["Cc", "Cf", "Cn", "Co", "Cs", "Mn", "Me", "Zl", "Zp"];

fn is_tone(c: char) -> bool {
    ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)
}

/// `(name, category)` of every named code point of UnicodeData.txt.
fn unicode_data(text: &str) -> BTreeMap<char, (String, String)> {
    let mut data = BTreeMap::new();
    for line in text.lines() {
        let mut fields = line.split(';');
        let (Some(code), Some(name), Some(category)) = (fields.next(), fields.next(), fields.next()) else { continue };
        // `<control>` and the first and last of a range are not names.
        if name.starts_with('<') {
            continue;
        }
        if let Some(c) = u32::from_str_radix(code, 16).ok().and_then(char::from_u32) {
            data.insert(c, (name.to_lowercase(), category.to_owned()));
        }
    }
    data
}

/// Regenerates the Unicode tables from `UnicodeData.txt` and CLDR's annotations (run by hand, see
/// the wrappers' headers): each source is the file named by `ALPHEUS_<NAME>`, refused unless it
/// matches `ALPHEUS_<NAME>_SHA256`. The names are `UNICODE_DATA`, `CLDR_EN`, `CLDR_FR`,
/// `CLDR_DERIVED_EN` and `CLDR_DERIVED_FR`; the emoji table must be generated first.
#[test]
#[ignore = "regenerates the Unicode tables from downloaded Unicode and CLDR files"]
fn regenerate_the_unicode_tables() {
    let (text, sha) = pinned("UNICODE_DATA");
    let data = unicode_data(&text);
    let mut en_sources = vec![Source { url: DATA_URL.into(), sha: sha.clone() }];
    let mut fr_sources = vec![Source { url: DATA_URL.into(), sha }];
    let (cldr_en, cldr_fr) = (Cldr::load("EN", &mut en_sources), Cldr::load("FR", &mut fr_sources));
    // A code point that is an emoji row alone, with or without U+FE0F, stays an emoji.
    let emoji: HashSet<char> = rows(Set::Emoji)
        .filter_map(|(_, row, _)| {
            let mut chars = row.symbol.chars().filter(|&c| c != '\u{fe0f}');
            chars.next().filter(|_| chars.next().is_none())
        })
        .collect();
    let mut chosen: Vec<char> = RANGES.iter().flat_map(|&(first, last)| first..=last).filter_map(char::from_u32).collect();
    let in_ranges = chosen.len();
    chosen.extend(cldr_en.single_code_points());
    chosen.sort_unstable();
    chosen.dedup();
    let (mut en, mut fr, mut rows_out, mut annotated) = (String::new(), String::new(), 0, 0);
    for c in chosen {
        let Some((name, category)) = data.get(&c) else { continue };
        if LEFT_OUT.contains(&category.as_str()) || emoji.contains(&c) || is_tone(c) {
            continue;
        }
        let symbol = c.to_string();
        let keywords = |cldr: &Cldr| cldr.get(&symbol).map(|a| a.keywords.clone()).unwrap_or_default();
        let french = cldr_fr.get(&symbol).map(|a| a.tts.clone()).unwrap_or_default();
        en.push_str(&table_line(&symbol, name, &keywords(&cldr_en), Some(false)));
        fr.push_str(&table_line(&symbol, &french, &keywords(&cldr_fr), None));
        rows_out += 1;
        annotated += usize::from(cldr_en.get(&symbol).is_some());
    }
    println!("{rows_out} rows ({annotated} annotated by CLDR); {in_ranges} code points in the ranges");
    let copyright = [UNICODE_COPYRIGHT, CLDR_COPYRIGHT];
    write("unicode.txt", &en);
    write("unicode_fr.txt", &fr);
    write(
        "unicode.rs",
        &wrapper(
            "unicode::regenerate_the_unicode_tables",
            &en_sources,
            &copyright,
            "symbol\\tname\\tkeywords\\tfolded\\tflags\\n",
            rows_out,
            "UNICODE",
            "unicode",
        ),
    );
    write(
        "unicode_fr.rs",
        &wrapper(
            "unicode::regenerate_the_unicode_tables",
            &fr_sources,
            &copyright,
            "symbol\\tname\\tkeywords\\tfolded\\n",
            rows_out,
            "UNICODE_FR",
            "unicode_fr",
        ),
    );
}

const EN: &str = super::super::unicode::UNICODE;
const FR: &str = super::super::unicode_fr::UNICODE_FR;

#[test]
fn the_unicode_tables_are_well_formed() {
    assert!(EN.ends_with('\n') && FR.ends_with('\n'));
    for line in EN.lines() {
        assert_eq!(line.matches('\t').count(), 4, "{line:?}");
    }
    for line in FR.lines() {
        assert_eq!(line.matches('\t').count(), 3, "{line:?}");
    }
    let (en, fr) = (parsed(EN), parsed(FR));
    check_folded_lines(&en);
    check_folded_lines(&fr);
    println!("{} Unicode rows", en.len());
    assert!((1000..=2000).contains(&en.len()), "{} rows", en.len());
    assert_eq!(en.len(), fr.len());
    let mut last = '\0';
    for (e, f) in en.iter().zip(&fr) {
        assert_eq!(e.symbol, f.symbol);
        let mut chars = e.symbol.chars();
        let c = chars.next().unwrap();
        assert!(chars.next().is_none(), "{:?} is not one code point", e.symbol);
        assert!(c > last, "{c:?} after {last:?}");
        last = c;
        assert!(!e.name.is_empty(), "{c:?} has no name");
        assert!(!is_tone(c));
    }
    // Both tables are read in lockstep.
    let walked: Vec<(Line, Line)> = rows(Set::Unicode).map(|(_, e, f)| (e, f)).collect();
    assert_eq!(walked.len(), en.len());
}

#[test]
fn no_code_point_is_in_two_sets() {
    let emoji: HashSet<String> = rows(Set::Emoji).map(|(_, e, _)| e.symbol.replace('\u{fe0f}', "")).collect();
    for (_, e, _) in rows(Set::Unicode) {
        assert!(!emoji.contains(&e.symbol.replace('\u{fe0f}', "")), "{:?} is an emoji row too", e.symbol);
    }
    assert!(rows(Set::Emoji).any(|(_, e, _)| e.symbol == "\u{2764}\u{fe0f}"));
    assert!(rows(Set::Unicode).all(|(_, e, _)| e.symbol != "\u{2764}"));
}

#[test]
fn the_unicode_tables_keep_their_licence_notice() {
    for (name, wrapper) in [("unicode.rs", include_str!("../unicode.rs")), ("unicode_fr.rs", include_str!("../unicode_fr.rs"))] {
        let header: String = wrapper.lines().take_while(|l| l.starts_with("//")).collect::<Vec<_>>().join("\n");
        for needed in ["Unicode License v3", "sha256 ", "https://", "Do not edit by hand.", "NOTICE", "\u{a9} 20", "Inc."] {
            assert!(header.contains(needed), "{needed:?} missing from {name}'s header:\n{header}");
        }
    }
    let notice = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../NOTICE")).unwrap();
    assert!(notice.contains("UnicodeData.txt"), "UnicodeData.txt missing from NOTICE");
}

fn row_of(symbol: &str) -> (Line<'static>, Line<'static>) {
    rows(Set::Unicode).find(|(_, e, _)| e.symbol == symbol).map(|(_, e, f)| (e, f)).unwrap_or_else(|| panic!("{symbol:?} is not a row"))
}

#[test]
fn everyday_symbols_are_there() {
    assert_eq!(row_of("\u{20AC}").0.name, "euro sign");
    let (arrow, french) = row_of("\u{2192}");
    assert_eq!(arrow.name, "rightwards arrow");
    assert!(french.name.contains("flèche"), "{:?}", french.name);
    assert_eq!(row_of("\u{2260}").0.name, "not equal to");
    assert_eq!(row_of("\u{3BB}").0.name, "greek small letter lamda");
    assert_eq!(row_of("\u{2500}").0.name, "box drawings light horizontal");
    assert_eq!(row_of("\u{D7}").0.name, "multiplication sign");
    // CLDR annotates ASCII punctuation: it is searchable too.
    assert_eq!(row_of("#").0.name, "number sign");
    // The hair components are not emoji rows (emoji-test.txt lists them as components) but CLDR
    // annotates them and the French name exists: they are accepted here, found by `red hair`.
    assert_eq!(row_of("\u{1F9B0}").0.name, "emoji component red hair");
    // Control, format and separator characters (a bidi override, the soft hyphen), combining marks
    // and the emoji's skin tones are not rows; the plain space is.
    let hidden = ['\u{85}', '\u{ad}', '\u{300}', '\u{200b}', '\u{2028}', '\u{2029}', '\u{202e}', '\u{2066}', '\u{1F3FB}'];
    assert!(rows(Set::Unicode).all(|(_, e, _)| !e.symbol.starts_with(hidden)));
    assert!(rows(Set::Unicode).any(|(_, e, _)| e.symbol == "\u{2003}"));
}
