//! The Nerd Font glyph table: its generator and its checks.

use super::pinned::pinned;
use super::shared::{Source, check_folded_lines, parsed, table_line, wrapper_noticing, write};
use crate::features::launcher::symbols::{Set, rows};
use std::collections::{BTreeMap, HashSet};

const EN: &str = super::super::nerd::NERD;

#[test]
fn a_pre_3_glyph_file_is_refused() {
    let old = r#"{"nf-mdi-heart":{"char":"","code":"f2d1"}}"#;
    assert_eq!(nerd_rows(old).unwrap_err(), "pre-3.0 glyph names");
    // The 3.x file spells the ids without `nf-`: the old names are `mdi-...` there.
    let old = r#"{"mdi-heart":{"char":"","code":"f2d1"}}"#;
    assert_eq!(nerd_rows(old).unwrap_err(), "pre-3.0 glyph names");
}

#[test]
fn aliases_are_deduplicated() {
    let json = r#"{"METADATA":{"version":"3.5.1"},
        "md-heart_outline":{"char":"","code":"f2d1"},
        "fa-heart":{"char":"","code":"f2d1"},
        "fa-hearts":{"char":"","code":"f2d1"},
        "md-star":{"char":"","code":"f01"}}"#;
    // One line per code point, the shortest id winning and the others kept as its aliases, in
    // code point order.
    assert_eq!(nerd_rows(json).unwrap(), "\u{f01}\tnf-md-star\t\t\t\n\u{f2d1}\tnf-fa-heart\tnf-fa-hearts|nf-md-heart_outline\t\t\n");
}

#[test]
fn equal_length_ids_go_alphabetically() {
    let json = r#"{"b-x":{"char":"","code":"e001"},"a-x":{"char":"","code":"e001"}}"#;
    assert_eq!(nerd_rows(json).unwrap(), "\u{e001}\tnf-a-x\tnf-b-x\t\t\n");
}

#[test]
fn the_nerd_table_is_well_formed() {
    assert!(EN.ends_with('\n'));
    for line in EN.lines() {
        assert_eq!(line.matches('\t').count(), 4, "{line:?}");
    }
    let lines = parsed(EN);
    check_folded_lines(&lines);
    println!("{} Nerd rows", lines.len());
    assert!((9000..=12000).contains(&lines.len()), "{} rows", lines.len());
    let other: HashSet<String> =
        [Set::Emoji, Set::Unicode].into_iter().flat_map(rows).map(|(_, e, _)| e.symbol.replace('\u{fe0f}', "")).collect();
    let mut last = '\0';
    for l in &lines {
        assert!(l.name.starts_with("nf-"), "{l:?}");
        assert!(!l.tone, "{l:?}");
        let mut chars = l.symbol.chars();
        let c = chars.next().unwrap();
        assert!(chars.next().is_none(), "{:?} is not one code point", l.symbol);
        assert!(c > last, "{c:?} after {last:?}");
        last = c;
        assert!(!other.contains(l.symbol), "{:?} is in another set", l.symbol);
    }
    // No French table: the walk yields a default line for it.
    assert!(rows(Set::Nerd).all(|(_, _, f)| f.symbol.is_empty()));
    assert_eq!(rows(Set::Nerd).count(), lines.len());
}

#[test]
fn the_nerd_table_keeps_its_licence_notice() {
    let wrapper = include_str!("../nerd.rs");
    let header: String = wrapper.lines().take_while(|l| l.starts_with("//")).collect::<Vec<_>>().join("\n");
    for needed in [
        "Nerd Fonts v3.5.1",
        "sha256 ",
        "https://",
        "Do not edit by hand.",
        "NOTICE",
        "MIT License",
        "Ryan L McIntyre",
        "regenerate_the_nerd_table",
    ] {
        assert!(header.contains(needed), "{needed:?} missing from the header:\n{header}");
    }
    let notice = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../NOTICE")).unwrap();
    for needed in ["glyphnames.json", "Copyright (c) 2014 Ryan L McIntyre", "Permission is hereby granted, free of charge"] {
        assert!(notice.contains(needed), "{needed:?} missing from NOTICE");
    }
}

#[test]
fn well_known_glyphs_are_there() {
    let find = |id: &str| rows(Set::Nerd).find(|(_, e, _)| e.name == id).map(|(_, e, _)| e.symbol);
    assert_eq!(find("nf-md-heart"), Some("\u{f02d1}"));
    assert!(rows(Set::Nerd).any(|(_, e, _)| e.name.starts_with("nf-fa-")));
}

const URL: &str = "https://raw.githubusercontent.com/ryanoasis/nerd-fonts/v3.5.1/glyphnames.json";

const NOTICE: &str = "Nerd Fonts v3.5.1: glyphnames.json, The MIT License (MIT)\n\
     Copyright (c) 2014 Ryan L McIntyre\n\
     https://github.com/ryanoasis/nerd-fonts/blob/v3.5.1/LICENSE\n\
     The licence text is in the NOTICE file at the root of this repository.";

/// The table's lines for a `glyphnames.json`: one per code point (the shortest id, then the
/// alphabetical one, wins; the others are its aliases, in that order), by code point, the id spelled `nf-...` as the glyph classes and the
/// fonts' own names are. A file of the 2.x names (`mdi-`) is refused.
pub(super) fn nerd_rows(json: &str) -> Result<String, String> {
    let names: serde_json::Value = serde_json::from_str(json).map_err(|_| "not a JSON object".to_owned())?;
    let mut by_code: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for (key, glyph) in names.as_object().ok_or("not a JSON object")? {
        if key == "METADATA" {
            continue;
        }
        let id = if key.starts_with("nf-") { key.clone() } else { format!("nf-{key}") };
        if id.starts_with("nf-mdi-") {
            return Err("pre-3.0 glyph names".into());
        }
        let code = glyph["code"].as_str().and_then(|c| u32::from_str_radix(c, 16).ok()).ok_or("a glyph without a code")?;
        by_code.entry(code).or_default().push(id);
    }
    let mut table = String::new();
    for (code, mut ids) in by_code {
        let symbol = char::from_u32(code).ok_or("a code that is not a character")?;
        ids.sort_by(|a, b| (a.len(), a).cmp(&(b.len(), b)));
        let kept = ids.remove(0);
        table.push_str(&table_line(&symbol.to_string(), &kept, &ids, Some(false)));
    }
    Ok(table)
}

/// The ids the generator drops for a code point are aliases of the kept row: `:nf bathtub` and
/// `:nf euro` find the rows whose kept ids are `nf-fa-s15` and `nf-fa-eur`.
#[test]
fn a_dropped_id_is_found_as_an_alias() {
    use crate::features::launcher::matching::{Ranker, Source};
    use std::collections::HashMap;
    for (needle, kept, alias) in [("nf bathtub", "nf-fa-s15", "nf-fa-bathtub"), ("nf euro", "nf-fa-eur", "nf-fa-euro")] {
        let line = parsed(EN).into_iter().find(|l| l.name == kept).unwrap_or_else(|| panic!("{kept} is no row"));
        assert!(line.keywords.split('|').any(|k| k == alias), "{kept} lacks {alias}: {line:?}");
        let hits = Ranker::new().rank_symbols(needle, 20, true, &HashMap::new());
        let found = hits
            .iter()
            .any(|h| matches!(h.source, Source::Symbol(r) if crate::features::launcher::symbols::shown(r).is_some_and(|l| l.name == kept)));
        assert!(found, "{needle:?} does not list {kept}");
    }
}

/// The lines of `table` whose symbol is no row of the emoji or the Unicode set (the first set
/// that has a code point keeps it), and how many it left out.
fn without_other_sets(table: &str) -> (String, usize) {
    let other: HashSet<String> =
        [Set::Emoji, Set::Unicode].into_iter().flat_map(rows).map(|(_, e, _)| e.symbol.replace('\u{fe0f}', "")).collect();
    let (mut kept, mut left_out) = (String::new(), 0);
    for line in table.lines() {
        if other.contains(line.split('\t').next().unwrap_or_default()) {
            left_out += 1;
        } else {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    (kept, left_out)
}

/// Regenerates the Nerd table from Nerd Fonts' `glyphnames.json` (run by hand, see the wrapper's
/// header): the source is the file named by `ALPHEUS_NERD_GLYPHNAMES`, refused unless it matches
/// `ALPHEUS_NERD_GLYPHNAMES_SHA256`; the emoji and Unicode tables must be generated first.
#[test]
#[ignore = "regenerates the Nerd table from a downloaded glyphnames.json"]
fn regenerate_the_nerd_table() {
    let (json, sha) = pinned("NERD_GLYPHNAMES");
    let all = nerd_rows(&json).unwrap();
    let (table, left_out) = without_other_sets(&all);
    let count = table.lines().count();
    println!("{count} rows ({left_out} left to the emoji and Unicode sets)");
    write("nerd.txt", &table);
    let sources = [Source { url: URL.into(), sha }];
    let shape = "symbol\\tname\\tkeywords\\tfolded\\tflags\\n";
    write("nerd.rs", &wrapper_noticing("nerd::regenerate_the_nerd_table", &sources, &[], NOTICE, shape, count, "NERD", "nerd"));
}
