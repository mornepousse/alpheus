//! The ranking of the symbol picker: the needle and the tables' text are both folded; a row is
//! kept by the tier of its best language (name prefix, then keywords prefix) and, only when no row
//! reached a tier, by a fuzzy match. Pure: tables in, hits out, nothing can panic.

use super::{Line, Row, Set, fold, line};
use crate::features::launcher::matching::{Hit, SCORE_BUCKET, Source};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Matcher, Utf32Str};
use std::cmp::Reverse;
use std::collections::HashMap;

/// The words of a text: its runs of letters and digits.
pub(super) fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
}

/// How a row matched: the order of the list (`Fuzzy` is last).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Tier {
    Name,
    Alias,
    Fuzzy,
}

/// `Name` when every needle word is the prefix of a word of `name`, otherwise `Alias` (the keywords) when it is
/// so of `keywords`; both folded. An empty needle is a prefix of anything: the caller has none.
pub(super) fn prefix_tier(needle: &[&str], name: &str, keywords: &str) -> Option<Tier> {
    let all = |text: &str| needle.iter().all(|n| words(text).any(|w| w.starts_with(n)));
    if all(name) {
        Some(Tier::Name)
    } else if all(keywords) {
        Some(Tier::Alias)
    } else {
        None
    }
}

/// One set's English and French tables, line for line.
pub struct Table {
    pub set: Set,
    pub en: &'static str,
    pub fr: &'static str,
}

/// A row that matched, in one language, before it is sorted.
struct Found {
    tier: Tier,
    /// The bytes of the name that matched: of two equal matches the shorter name is the tighter.
    len: usize,
    hit: Hit,
}

/// What a keystroke walks with: the folded needle's pattern and the matcher's buffer.
struct Scan<'a> {
    matcher: &'a mut Matcher,
    pattern: Pattern,
    words: Vec<&'a str>,
    buf: Vec<char>,
}

impl Scan<'_> {
    fn score(&mut self, text: &str) -> Option<u32> {
        self.pattern.score(Utf32Str::new(text, &mut self.buf), self.matcher)
    }

    /// The tier of a line and its score: the fuzzy score of the text that gave the tier, so that
    /// the rows of a tier order by how tight the match is, and a bucket more for a name that
    /// starts with the needle (`euro sign` before `globe showing europe`).
    fn prefix(&mut self, l: &Line<'_>) -> Option<(Tier, u32)> {
        let (name, keywords) = l.search();
        let tier = prefix_tier(&self.words, name, keywords)?;
        let mut score = self.score(if tier == Tier::Name { name } else { keywords }).unwrap_or(0);
        if tier == Tier::Name && words(name).next().zip(self.words.first()).is_some_and(|(w, n)| w.starts_with(n)) {
            score += SCORE_BUCKET;
        }
        Some((tier, score))
    }

    /// The fuzzy score of a line: its name, else its keywords.
    fn fuzzy(&mut self, l: &Line<'_>) -> Option<u32> {
        let (name, keywords) = l.search();
        self.score(name).or_else(|| self.score(keywords))
    }
}

/// The better of the English and the French match (the English one on a tie): a lower tier, then
/// a higher score.
fn better(en: Option<(Tier, u32)>, fr: Option<(Tier, u32)>) -> Option<(Tier, u32, bool)> {
    match (en, fr) {
        (Some(e), Some(f)) if (f.0, Reverse(f.1)) < (e.0, Reverse(e.1)) => Some((f.0, f.1, true)),
        (Some(e), _) => Some((e.0, e.1, false)),
        (None, Some(f)) => Some((f.0, f.1, true)),
        (None, None) => None,
    }
}

/// Every row of `tables` in lockstep, as (row, English line, French line).
fn walk(tables: &[Table]) -> impl Iterator<Item = (Row, Line<'static>, Line<'static>)> + '_ {
    tables.iter().flat_map(|t| {
        let mut french = line::lines(t.fr);
        line::lines(t.en).map(move |(en, e)| {
            let (fr, f) = french.next().unwrap_or_default();
            (Row { set: t.set, en, fr, french: false }, e, f)
        })
    })
}

/// The rows whose name or keywords match `needle`, best first, at most `limit`; `frecency` (keyed
/// by symbol) breaks the ties. A needle with no word lists the symbols of `frecency` instead,
/// the most used first.
///
/// Sort key: Nerd rows last, then tier, then the score's bucket, then frecency, then the shorter
/// name, then the set, then the table's order.
/// A fuzzy match only counts when no row reached a tier: under the `limit`, fuzzy rows of one
/// set would otherwise crowd out the prefix rows of the next.
pub fn rank(matcher: &mut Matcher, needle: &str, tables: &[Table], limit: usize, frecency: &HashMap<&str, u32>) -> Vec<Hit> {
    let folded = fold(needle);
    let words: Vec<&str> = words(&folded).collect();
    if limit == 0 {
        return Vec::new();
    }
    if words.is_empty() {
        return recents(tables, limit, frecency);
    }
    let pattern = Pattern::parse(&folded, CaseMatching::Ignore, Normalization::Never);
    let mut scan = Scan { matcher, pattern, words, buf: Vec::new() };
    let mut found: Vec<Found> = Vec::new();
    for (row, en, fr) in walk(tables) {
        let (e, f) = (scan.prefix(&en), scan.prefix(&fr));
        if let Some((tier, score, french)) = better(e, f) {
            found.push(found_row(Row { french, ..row }, [&en, &fr], tier, score, frecency));
        }
    }
    if found.is_empty() {
        for (row, en, fr) in walk(tables) {
            let (e, f) = (scan.fuzzy(&en).map(|s| (Tier::Fuzzy, s)), scan.fuzzy(&fr).map(|s| (Tier::Fuzzy, s)));
            if let Some((tier, score, french)) = better(e, f) {
                found.push(found_row(Row { french, ..row }, [&en, &fr], tier, score, frecency));
            }
        }
    }
    found.sort_unstable_by_key(sort_key);
    found.truncate(limit);
    found.into_iter().map(|f| f.hit).collect()
}

/// A matched row: `lines` are its English and French lines, `row.french` says which one matched.
fn found_row(row: Row, lines: [&Line<'_>; 2], tier: Tier, score: u32, frecency: &HashMap<&str, u32>) -> Found {
    let shown = lines[usize::from(row.french)];
    let frecency = frecency.get(lines[0].symbol).copied().unwrap_or(0);
    Found { tier, len: shown.search().0.len(), hit: Hit { source: Source::Symbol(row), score, frecency } }
}

/// Nerd rows come after every other row, whatever their tier; then the tier, the score's bucket,
/// frecency, the shorter name, the set and the table's order.
fn sort_key(f: &Found) -> (bool, Tier, Reverse<u32>, Reverse<u32>, usize, Set, u32) {
    let Source::Symbol(row) = f.hit.source else { return (false, f.tier, Reverse(0), Reverse(0), 0, Set::Emoji, 0) };
    (row.set == Set::Nerd, f.tier, Reverse(f.hit.score / SCORE_BUCKET), Reverse(f.hit.frecency), f.len, row.set, row.en)
}

/// The rows whose symbol is in `frecency`, from one pass over the tables, the most used first.
fn recents(tables: &[Table], limit: usize, frecency: &HashMap<&str, u32>) -> Vec<Hit> {
    if frecency.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<Hit> = walk(tables)
        .filter_map(|(row, en, _)| {
            let frecency = *frecency.get(en.symbol)?;
            Some(Hit { source: Source::Symbol(row), score: 0, frecency })
        })
        .collect();
    hits.sort_unstable_by_key(|h| match h.source {
        Source::Symbol(row) => (Reverse(h.frecency), row.set, row.en),
        _ => (Reverse(h.frecency), Set::Emoji, 0),
    });
    hits.truncate(limit);
    hits
}

#[cfg(test)]
mod tests;
