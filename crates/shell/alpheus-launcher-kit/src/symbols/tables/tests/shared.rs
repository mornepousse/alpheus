//! What the table generators share: CLDR's annotations, the line writers, the wrapper's header.

use super::pinned::pinned;
use crate::symbols::fold::fold;
use crate::symbols::line::{self, Line};
use std::collections::HashMap;
use std::fmt::Write as _;

/// The CLDR release the annotations come from (built on Unicode 16.0).
const CLDR_URL: &str = "https://raw.githubusercontent.com/unicode-org/cldr-json/47.0.0/cldr-json";
/// The data's own copyright lines, which the Unicode License v3 wants with every copy.
pub(super) const UNICODE_COPYRIGHT: &str = "\u{a9} 2024 Unicode\u{ae}, Inc.";
pub(super) const CLDR_COPYRIGHT: &str = "Copyright \u{a9} 2015-2024 Unicode, Inc.";

/// A source file of a generator: where it comes from and the sha256 it was checked against.
pub(super) struct Source {
    pub url: String,
    pub sha: String,
}

/// A CLDR short name and keywords.
#[derive(Default, Clone)]
pub(super) struct Annotation {
    pub tts: String,
    pub keywords: Vec<String>,
}

/// One language's annotations, `annotations` first and `annotationsDerived` for what it lacks.
pub(super) struct Cldr {
    by_symbol: HashMap<String, Annotation>,
}

fn without_fe0f(symbol: &str) -> String {
    symbol.replace('\u{fe0f}', "")
}

impl Cldr {
    /// Reads `CLDR_<lang>` and `CLDR_DERIVED_<lang>` (pinned) and notes their sources.
    pub(super) fn load(lang: &str, sources: &mut Vec<Source>) -> Self {
        let mut by_symbol = HashMap::new();
        for (var, dir, file, key) in [
            (format!("CLDR_{lang}"), "cldr-annotations-full/annotations", "annotations", "annotations"),
            (format!("CLDR_DERIVED_{lang}"), "cldr-annotations-derived-full/annotationsDerived", "annotations", "annotationsDerived"),
        ] {
            let (text, sha) = pinned(&var);
            let lang = lang.to_ascii_lowercase();
            sources.push(Source { url: format!("{CLDR_URL}/{dir}/{lang}/{file}.json"), sha });
            let json: serde_json::Value = serde_json::from_str(&text).unwrap();
            for (symbol, note) in json[key]["annotations"].as_object().unwrap() {
                let words = |field: &str| -> Vec<String> {
                    note[field].as_array().into_iter().flatten().map(|w| w.as_str().unwrap().to_owned()).collect()
                };
                let annotation = Annotation { tts: words("tts").into_iter().next().unwrap_or_default(), keywords: words("default") };
                // The first source wins; a key is also kept without U+FE0F for the lookup.
                by_symbol.entry(symbol.clone()).or_insert_with(|| annotation.clone());
                by_symbol.entry(without_fe0f(symbol)).or_insert(annotation);
            }
        }
        Self { by_symbol }
    }

    /// Every key that is one code point (a trailing U+FE0F ignored): the characters CLDR annotates.
    pub(super) fn single_code_points(&self) -> impl Iterator<Item = char> + '_ {
        self.by_symbol.keys().filter_map(|k| {
            let mut chars = k.chars().filter(|&c| c != '\u{fe0f}');
            chars.next().filter(|_| chars.next().is_none())
        })
    }

    /// The annotation of `symbol`, else of `symbol` without U+FE0F.
    pub(super) fn get(&self, symbol: &str) -> Option<&Annotation> {
        self.by_symbol.get(symbol).or_else(|| self.by_symbol.get(&without_fe0f(symbol)))
    }
}

/// One table line: `symbol\tname\tkeywords\tfolded` and, for English, `\tflags`. The keywords are
/// stored folded, without the empty ones, the ones that repeat and the ones equal to the folded
/// name (which is searched anyway); `folded` is the folded name, empty when it is the name.
pub(super) fn table_line(symbol: &str, name: &str, keywords: &[String], tone: Option<bool>) -> String {
    for field in std::iter::once(symbol).chain(std::iter::once(name)).chain(keywords.iter().map(String::as_str)) {
        assert!(!field.contains(['\t', '\n', '\r']), "{field:?}");
    }
    assert!(keywords.iter().all(|k| !k.contains('|')), "the keywords hold a `|`: {keywords:?}");
    let folded_name = fold(name);
    let mut folded_keywords: Vec<String> = Vec::new();
    for word in keywords.iter().map(|k| fold(k)) {
        if !word.is_empty() && word != folded_name && !folded_keywords.contains(&word) {
            folded_keywords.push(word);
        }
    }
    let folded = if folded_name == name { "" } else { folded_name.as_str() };
    let mut line = format!("{symbol}\t{name}\t{}\t{folded}", folded_keywords.join("|"));
    if let Some(tone) = tone {
        line.push('\t');
        line.push_str(if tone { "t" } else { "" });
    }
    line.push('\n');
    line
}

/// The Unicode License v3 paragraph of a wrapper's header.
const UNICODE_NOTICE: &str = "The data is distributed under the Unicode License v3, whose copyright and permission\n\
     notice is in the NOTICE file at the root of this repository\n\
     (https://www.unicode.org/license.txt).";

/// The wrapper `<name>.rs`: the header and the one constant over `<name>.txt`.
pub(super) fn wrapper(
    generator: &str,
    sources: &[Source],
    copyright: &[&str],
    shape: &str,
    rows: usize,
    constant: &str,
    file: &str,
) -> String {
    wrapper_noticing(generator, sources, copyright, UNICODE_NOTICE, shape, rows, constant, file)
}

/// `wrapper` for data under another licence: `notice` is the paragraph (lines joined by `\n`)
/// that says where the licence text is.
#[expect(clippy::too_many_arguments, reason = "each part of a generated table's header")]
pub(super) fn wrapper_noticing(
    generator: &str,
    sources: &[Source],
    copyright: &[&str],
    notice: &str,
    shape: &str,
    rows: usize,
    constant: &str,
    file: &str,
) -> String {
    let mut out = format!("// Generated by `alpheus_launcher_kit::symbols::tables::tests::{generator}` from:\n");
    for Source { url, sha } in sources {
        let _ = writeln!(out, "//   {url}\n//     sha256 {sha}");
    }
    let _ = writeln!(out, "// {rows} lines of `{shape}`, see line.rs. Do not edit by hand.\n//");
    for line in copyright {
        let _ = writeln!(out, "// {line}");
    }
    for line in notice.lines() {
        let _ = writeln!(out, "// {}", line.trim_start());
    }
    let _ = write!(out, "\npub(super) const {constant}: &str = include_str!(\"{file}.txt\");\n");
    out
}

/// Writes `tables/<name>`.
pub(super) fn write(name: &str, content: &str) {
    std::fs::write(format!("{}/src/symbols/tables/{name}", env!("CARGO_MANIFEST_DIR")), content).unwrap();
}

/// The English and French lines of a table, as `(symbol, name, keywords)` for a table check.
pub(super) fn parsed(table: &'static str) -> Vec<Line<'static>> {
    table.lines().map(|l| line::parse(l).unwrap_or_else(|| panic!("a line that does not parse: {l:?}"))).collect()
}

/// What every table line keeps (see `line.rs`): keywords folded and without a repeat or the name,
/// a folded name only where it differs.
pub(super) fn check_folded_lines(lines: &[Line<'static>]) {
    for l in lines {
        let folded_name = fold(l.name);
        let expected = if folded_name == l.name { "" } else { folded_name.as_str() };
        assert_eq!(l.folded, expected, "{l:?}");
        assert_eq!(fold(l.keywords), l.keywords, "keywords not folded: {l:?}");
        let words: Vec<&str> = if l.keywords.is_empty() { Vec::new() } else { l.keywords.split('|').collect() };
        for (i, word) in words.iter().enumerate() {
            assert!(!word.is_empty() && *word != folded_name && !words[..i].contains(word), "{word:?} in {l:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn keywords_are_stored_folded_and_once() {
        let line = table_line("\u{2764}", "cœur rouge", &words(&["Émoticône", "emoticone", "", "cœur", "coeur rouge", "coeur"]), None);
        assert_eq!(line, "\u{2764}\tcœur rouge\temoticone|coeur\tcoeur rouge\n");
    }

    #[test]
    fn a_name_that_is_folded_has_no_folded_field() {
        assert_eq!(table_line("a", "arrow", &words(&["pointer"]), Some(true)), "a\tarrow\tpointer\t\tt\n");
        assert_eq!(table_line("a", "arrow", &[], Some(false)), "a\tarrow\t\t\t\n");
    }

    #[test]
    #[should_panic(expected = "hold a `|`")]
    fn a_bar_in_the_keywords_is_refused() {
        table_line("a", "arrow", &words(&["a|b"]), None);
    }
}
