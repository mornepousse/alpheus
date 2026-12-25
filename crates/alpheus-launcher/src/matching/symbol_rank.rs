//! The ranking of the symbol picker, by tier and then by fuzzy match.
//!
//! The needle and the tables' text are both folded; a row is
//! kept by the tier of its best language (name prefix, then keywords prefix) and, only when no row
//! reached a tier, by a fuzzy match. Pure: tables in, hits out, nothing can panic.

use crate::matching::hit::Hit;
use crate::matching::ranker::SCORE_BUCKET;
use crate::matching::source::Source;
use alpheus_launcher_kit::symbols::fold::fold;
use alpheus_launcher_kit::symbols::line::{self, Line};
use alpheus_launcher_kit::symbols::row::Row;
use alpheus_launcher_kit::symbols::set::Set;
use alpheus_launcher_kit::symbols::table::Table;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Matcher, Utf32Str};
use std::cmp::Reverse;
use std::collections::HashMap;

/// How a row matched: the order of the list (`Fuzzy` is last).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Tier {
    Name,
    Alias,
    Fuzzy,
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

/// The words of a text: its runs of letters and digits.
pub(super) fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
}

/// Whether a word of `text` starts with `n`: `n` occurs in `text` right after a character that is
/// not a letter or a digit (or at its start). The same answer as walking the words, but a
/// substring search skips most of a line without splitting it. An empty `n` is a prefix of any word.
pub(super) fn starts_a_word(text: &str, n: &str) -> bool {
    let Some(first) = n.chars().next() else { return words(text).next().is_some() };
    let mut from = 0;
    while let Some(i) = text[from..].find(n) {
        let at = from + i;
        if !text[..at].chars().next_back().is_some_and(char::is_alphanumeric) {
            return true;
        }
        from = at + first.len_utf8();
    }
    false
}

/// `Name` when every needle word is the prefix of a word of `name`, otherwise `Alias` (the keywords) when it is
/// so of `keywords`; both folded. An empty needle is a prefix of anything: the caller has none.
pub(super) fn prefix_tier(needle: &[&str], name: &str, keywords: &str) -> Option<Tier> {
    let all = |text: &str| needle.iter().all(|n| starts_a_word(text, n));
    if all(name) {
        Some(Tier::Name)
    } else if all(keywords) {
        Some(Tier::Alias)
    } else {
        None
    }
}

impl Scan<'_> {
    fn score(&mut self, text: &str) -> Option<u32> {
        self.pattern.score(Utf32Str::new(text, &mut self.buf), self.matcher)
    }

    /// The tier of a line, without its score.
    fn tier(&self, l: &Line<'_>) -> Option<Tier> {
        let (name, keywords) = l.search();
        prefix_tier(&self.words, name, keywords)
    }

    /// The score of a line of `tier`: the fuzzy score of the text that gave the tier, so that
    /// the rows of a tier order by how tight the match is, and a bucket more for a name that
    /// starts with the needle (`euro sign` before `globe showing europe`).
    fn prefix(&mut self, l: &Line<'_>, tier: Tier) -> (Tier, u32) {
        let (name, keywords) = l.search();
        let mut score = self.score(if tier == Tier::Name { name } else { keywords }).unwrap_or(0);
        if tier == Tier::Name && words(name).next().zip(self.words.first()).is_some_and(|(w, n)| w.starts_with(n)) {
            score += SCORE_BUCKET;
        }
        (tier, score)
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

/// Every row of `tables` in lockstep, as (row, English line, French line). With `must`, only the
/// rows where the English or the French line contains it: the lines that cannot match are not even
/// parsed (a row needs every needle word to start a word of its text, so each word occurs in it).
fn walk<'a>(tables: &'a [Table], must: Option<&'a str>) -> impl Iterator<Item = (Row, Line<'static>, Line<'static>)> + 'a {
    tables.iter().flat_map(move |t| {
        let mut french = t.fr.split_inclusive('\n');
        let (mut offset, mut fr_offset) = (0, 0);
        t.en.split_inclusive('\n').filter_map(move |en_raw| {
            let start = offset;
            offset += en_raw.len();
            let fr_raw = french.next().unwrap_or("");
            let fr_start = if fr_raw.is_empty() { 0 } else { fr_offset };
            fr_offset += fr_raw.len();
            if must.is_some_and(|m| !en_raw.contains(m) && !fr_raw.contains(m)) {
                return None;
            }
            let e = line::parse(en_raw.trim_end_matches('\n'))?;
            let f = line::parse(fr_raw.trim_end_matches('\n')).unwrap_or_default();
            let at = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
            Some((Row { set: t.set, en: at(start), fr: at(fr_start), french: false }, e, f))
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
    let must = words.iter().copied().max_by_key(|w| w.len());
    let pattern = Pattern::parse(&folded, CaseMatching::Ignore, Normalization::Never);
    let mut scan = Scan { matcher, pattern, words, buf: Vec::new() };
    let mut found: Vec<Found> = Vec::new();
    // How many rows each (Nerd, tier) group holds so far. The sort puts the Nerd rows last, then
    // orders by tier, so a row with `limit` rows in groups ahead of its own can never be shown:
    // it is not scored (the nucleo score is what a keystroke costs).
    let mut counts = [[0usize; 2]; 2];
    for t in tables {
        // The Nerd table is the last: with `limit` rows of the others it cannot show a row, so
        // its lines are not even looked at.
        if t.set == Set::Nerd && counts[0].iter().sum::<usize>() >= limit {
            continue;
        }
        for (row, en, fr) in walk(std::slice::from_ref(t), must) {
            let (te, tf) = (scan.tier(&en), scan.tier(&fr));
            let Some(best) = te.into_iter().chain(tf).min() else { continue };
            let (nerd, rank) = (usize::from(row.set == Set::Nerd), best as usize);
            let ahead: usize = counts[..nerd].iter().flatten().sum::<usize>() + counts[nerd][..rank].iter().sum::<usize>();
            if ahead >= limit {
                continue;
            }
            counts[nerd][rank] += 1;
            let e = te.filter(|t| *t == best).map(|t| scan.prefix(&en, t));
            let f = tf.filter(|t| *t == best).map(|t| scan.prefix(&fr, t));
            if let Some((tier, score, french)) = better(e, f) {
                found.push(found_row(Row { french, ..row }, [&en, &fr], tier, score, frecency));
            }
        }
    }
    if found.is_empty() {
        for (row, en, fr) in walk(tables, None) {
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
    let mut hits: Vec<Hit> = walk(tables, None)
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
