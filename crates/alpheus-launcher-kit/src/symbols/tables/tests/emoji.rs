//! The emoji tables: their generator and their checks.

use super::pinned::pinned;
use super::shared::{CLDR_COPYRIGHT, Cldr, Source, UNICODE_COPYRIGHT, check_folded_lines, parsed, table_line, wrapper, write};
use crate::symbols::line::Line;
use crate::symbols::lookup::{line, line_fr, rows};
use crate::symbols::row::Row;
use crate::symbols::set::Set;

const EMOJI_URL: &str = "https://www.unicode.org/Public/emoji/16.0/emoji-test.txt";
const DATA_URL: &str = "https://www.unicode.org/Public/16.0.0/ucd/emoji/emoji-data.txt";

fn is_tone(code_point: u32) -> bool {
    (0x1F3FB..=0x1F3FF).contains(&code_point)
}

/// The code points `emoji-data.txt` lists under `Emoji_Modifier_Base`.
fn modifier_bases(data: &str) -> Vec<u32> {
    let mut bases = Vec::new();
    for line in data.lines() {
        let Some((range, property)) = line.split('#').next().unwrap().split_once(';') else { continue };
        if property.trim() != "Emoji_Modifier_Base" {
            continue;
        }
        let (first, last) = range.trim().split_once("..").unwrap_or_else(|| (range.trim(), range.trim()));
        let (first, last) = (u32::from_str_radix(first, 16).unwrap(), u32::from_str_radix(last, 16).unwrap());
        bases.extend(first..=last);
    }
    bases
}

/// Whether a row takes a skin tone: exactly one modifier base among its code points, the first.
/// The second value says the row has a base and is left neutral all the same.
fn tone_capable(symbol: &str, bases: &[u32]) -> (bool, bool) {
    let found: Vec<usize> = symbol.chars().enumerate().filter(|(_, c)| bases.contains(&u32::from(*c))).map(|(i, _)| i).collect();
    let capable = found == [0];
    (capable, !capable && !found.is_empty())
}

/// Regenerates the emoji tables from Unicode's `emoji-test.txt` and `emoji-data.txt` and CLDR's
/// annotations (run by hand, see the wrappers' headers): each source is the file named by
/// `ALPHEUS_<NAME>`, refused unless it matches `ALPHEUS_<NAME>_SHA256`. The names are `EMOJI_TEST`,
/// `EMOJI_DATA`, `CLDR_EN`, `CLDR_FR`, `CLDR_DERIVED_EN` and `CLDR_DERIVED_FR`.
#[test]
#[ignore = "regenerates the emoji tables from downloaded Unicode and CLDR files"]
fn regenerate_the_emoji_tables() {
    let (test, test_sha) = pinned("EMOJI_TEST");
    let (data, data_sha) = pinned("EMOJI_DATA");
    let mut en_sources =
        vec![Source { url: EMOJI_URL.into(), sha: test_sha.clone() }, Source { url: DATA_URL.into(), sha: data_sha.clone() }];
    let mut fr_sources = vec![Source { url: EMOJI_URL.into(), sha: test_sha }, Source { url: DATA_URL.into(), sha: data_sha }];
    let (cldr_en, cldr_fr) = (Cldr::load("EN", &mut en_sources), Cldr::load("FR", &mut fr_sources));
    let bases = modifier_bases(&data);
    let (mut en, mut fr) = (String::new(), String::new());
    let (mut rows, mut tones, mut left_neutral) = (0, 0, 0);
    for entry in test.lines() {
        let Some((fields, comment)) = entry.split_once('#') else { continue };
        let Some((code_points, status)) = fields.split_once(';') else { continue };
        if status.trim() != "fully-qualified" || code_points.split_whitespace().any(|c| u32::from_str_radix(c, 16).is_ok_and(is_tone)) {
            continue;
        }
        // The comment reads `<emoji> E<version> <name>`.
        let mut words = comment.trim().splitn(3, ' ');
        let (symbol, _version, name) = (words.next().unwrap(), words.next().unwrap(), words.next().unwrap());
        let (capable, neutral) = tone_capable(symbol, &bases);
        let keywords = |cldr: &Cldr| cldr.get(symbol).map(|a| a.keywords.clone()).unwrap_or_default();
        en.push_str(&table_line(symbol, name, &keywords(&cldr_en), Some(capable)));
        let french = cldr_fr.get(symbol).map(|a| a.tts.clone()).unwrap_or_default();
        fr.push_str(&table_line(symbol, &french, &keywords(&cldr_fr), None));
        rows += 1;
        tones += usize::from(capable);
        left_neutral += usize::from(neutral);
    }
    println!("{rows} rows, {tones} take a skin tone, {left_neutral} left neutral (two bases or a base that is not first)");
    let copyright = [UNICODE_COPYRIGHT, CLDR_COPYRIGHT];
    write("emoji.txt", &en);
    write("emoji_fr.txt", &fr);
    write(
        "emoji.rs",
        &wrapper(
            "emoji::regenerate_the_emoji_tables",
            &en_sources,
            &copyright,
            "symbol\\tname\\tkeywords\\tfolded\\tflags\\n",
            rows,
            "EMOJI",
            "emoji",
        ),
    );
    write(
        "emoji_fr.rs",
        &wrapper(
            "emoji::regenerate_the_emoji_tables",
            &fr_sources,
            &copyright,
            "symbol\\tname\\tkeywords\\tfolded\\n",
            rows,
            "EMOJI_FR",
            "emoji_fr",
        ),
    );
}

const EN: &str = super::super::emoji::EMOJI;
const FR: &str = super::super::emoji_fr::EMOJI_FR;

#[test]
fn the_emoji_tables_are_well_formed() {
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
    assert_eq!(en.len(), 1906);
    assert_eq!(fr.len(), en.len());
    let mut seen = std::collections::HashSet::new();
    for (e, f) in en.iter().zip(&fr) {
        assert_eq!(e.symbol, f.symbol);
        assert!(seen.insert(e.symbol), "{:?} twice", e.symbol);
        assert!(!e.name.is_empty(), "{:?} has no name", e.symbol);
        assert!(!e.symbol.chars().any(|c| is_tone(u32::from(c))), "{:?}", e.symbol);
    }
    // Both tables are read in lockstep, and a row's offsets find its lines again.
    for (row, e, f) in rows(Set::Emoji) {
        assert_eq!(line(row), Some(e));
        assert_eq!(line_fr(row), Some(f));
    }
    assert_eq!(rows(Set::Emoji).count(), 1906);
    assert_eq!(line(Row { set: Set::Emoji, en: 1, fr: 0, french: false }), None);
}

/// The Unicode License v3 wants its notice with every copy of the data: in each wrapper's header
/// and, in full, in the repository's NOTICE file.
#[test]
fn the_emoji_tables_keep_their_licence_notice() {
    for (name, wrapper) in [("emoji.rs", include_str!("../emoji.rs")), ("emoji_fr.rs", include_str!("../emoji_fr.rs"))] {
        let header: String = wrapper.lines().take_while(|l| l.starts_with("//")).collect::<Vec<_>>().join("\n");
        for needed in ["Unicode License v3", "sha256 ", "https://", "Do not edit by hand.", "NOTICE", "\u{a9} 20", "Inc."] {
            assert!(header.contains(needed), "{needed:?} missing from {name}'s header:\n{header}");
        }
    }
    let notice = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../NOTICE")).unwrap();
    for needed in [
        "UNICODE LICENSE V3",
        "COPYRIGHT AND PERMISSION NOTICE",
        "Permission is hereby granted, free of charge",
        "THE DATA FILES AND SOFTWARE ARE PROVIDED \"AS IS\"",
    ] {
        assert!(notice.contains(needed), "{needed:?} missing from NOTICE");
    }
}

fn row_of(symbol: &str) -> (Line<'static>, Line<'static>) {
    rows(Set::Emoji).find(|(_, e, _)| e.symbol == symbol).map(|(_, e, f)| (e, f)).unwrap_or_else(|| panic!("{symbol:?} is not a row"))
}

#[test]
fn keywords_and_french_names_are_there() {
    let (en, fr) = row_of("\u{1F600}");
    assert_eq!(en.name, "grinning face");
    assert!(!fr.name.is_empty());
    assert!(en.keywords.split('|').any(|k| k == "face"), "{:?}", en.keywords);
    assert_eq!(row_of("\u{2764}\u{fe0f}").1.name, "cœur rouge");
    // A name with an accent is searched folded, and its keywords are stored folded.
    assert_eq!(row_of("\u{2764}\u{fe0f}").1.search().0, "coeur rouge");
    assert!(row_of("\u{1F600}").1.keywords.split('|').any(|k| k == "emoticone"));
}

#[test]
fn the_tone_bit_follows_the_modifier_base() {
    assert!(row_of("\u{1F44D}").0.tone);
    assert!(row_of("\u{261D}\u{fe0f}").0.tone);
    assert!(!row_of("\u{1F600}").0.tone);
    assert!(!row_of("\u{1F9D1}\u{200d}\u{1F91D}\u{200d}\u{1F9D1}").0.tone);
}
