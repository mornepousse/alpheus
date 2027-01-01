//! What `Ranker` ranks outside the catalog: symbols, clipboard rows, processes, and a name's marks.

use crate::matching::hit::Hit;
use crate::matching::ranker::{NAME_BONUS, Ranker, index};
use crate::matching::source::Source;
use crate::matching::symbol_rank;
use alpheus_config::launcher::snippets::Snippet;
use alpheus_launcher_kit::clipboard::history::clip_row::ClipRow;
use alpheus_launcher_kit::processes::proc_row::ProcRow;
use alpheus_launcher_kit::symbols;
use nucleo_matcher::Utf32Str;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use std::collections::HashMap;

impl Ranker {
    /// The `:` prefix: the symbols whose name or keys match `text` (see `symbols::rank`), or
    /// the recent ones for a needle with no words, at most `limit`; the Nerd glyphs only when `nerd`.
    /// `frecency` is keyed by symbol.
    pub fn rank_symbols(&mut self, text: &str, limit: usize, nerd: bool, frecency: &HashMap<&str, u32>) -> Vec<Hit> {
        let tables = symbols::lookup::tables();
        // The Nerd table is the last: left out, its pages are never read.
        let searched = if nerd { &tables[..] } else { &tables[..tables.len() - 1] };
        symbol_rank::rank(&mut self.matcher, text, searched, limit, frecency)
    }

    /// The `"` prefix and the clipboard mode: `rows` in their order (pinned first) for a blank
    /// `text`, else the rows whose whole folded preview matches (fuzzy, smart case), best score
    /// first, ties in row order. A blank `text` with an unpinned row ends with `ClipClear`.
    pub fn rank_clips(&mut self, text: &str, rows: &[ClipRow]) -> Vec<Hit> {
        let pattern = Pattern::parse(text, CaseMatching::Smart, Normalization::Smart);
        let hit = |i, score| Hit { source: Source::Clip(i), score, frecency: 0 };
        if pattern.atoms.is_empty() {
            let mut hits: Vec<Hit> = (0..rows.len()).map(|i| hit(i, 0)).collect();
            if rows.iter().any(|r| !r.pinned) {
                hits.push(Hit { source: Source::ClipClear, score: 0, frecency: 0 });
            }
            return hits;
        }
        let mut hits: Vec<Hit> = rows.iter().enumerate().filter_map(|(i, r)| Some(hit(i, self.score(&pattern, &r.preview)?))).collect();
        hits.sort_by(|a, b| b.score.cmp(&a.score).then(index(a.source).cmp(&index(b.source))));
        hits
    }

    /// The kill list: `rows` in their order for a blank `text`, else the rows whose name or whole
    /// command line matches (fuzzy, smart case), best score first, ties in row order. A name that
    /// matches outranks a command line that does (`NAME_BONUS`).
    pub fn rank_procs(&mut self, text: &str, rows: &[ProcRow]) -> Vec<Hit> {
        let pattern = Pattern::parse(text, CaseMatching::Smart, Normalization::Smart);
        let hit = |i, score| Hit { source: Source::Proc(i), score, frecency: 0 };
        if pattern.atoms.is_empty() {
            return (0..rows.len()).map(|i| hit(i, 0)).collect();
        }
        let mut hits = Vec::new();
        for (i, r) in rows.iter().enumerate() {
            let by_name = self.score(&pattern, &r.name).map(|s| s + NAME_BONUS);
            let best = by_name.max(self.score(&pattern, &r.cmdline));
            if let Some(score) = best {
                hits.push(hit(i, score));
            }
        }
        hits.sort_by(|a, b| b.score.cmp(&a.score).then(index(a.source).cmp(&index(b.source))));
        hits
    }

    /// The `;` prefix: `snippets` in file order for a blank `text`, else ranked by exact key,
    /// fuzzy key (`2 * NAME_BONUS`), name (`NAME_BONUS`) and body text; ties preserve file
    /// order.
    pub fn rank_snippets(&mut self, text: &str, snippets: &[Snippet]) -> Vec<Hit> {
        let trimmed = text.trim();
        let pattern = Pattern::parse(trimmed, CaseMatching::Smart, Normalization::Smart);
        let hit = |i, score| Hit { source: Source::Snippet(i), score, frecency: 0 };
        if pattern.atoms.is_empty() {
            return (0..snippets.len()).map(|i| hit(i, 0)).collect();
        }
        let mut hits = Vec::new();
        for (i, s) in snippets.iter().enumerate() {
            let exact_kw = (!s.key.is_empty() && s.key.eq_ignore_ascii_case(trimmed)).then_some(u32::MAX);
            let by_kw = (!s.key.is_empty()).then(|| self.score(&pattern, &s.key).map(|sc| sc.saturating_add(2 * NAME_BONUS))).flatten();
            let by_name = self.score(&pattern, &s.name).map(|sc| sc.saturating_add(NAME_BONUS));
            let by_text = self.score(&pattern, &s.text);
            if let Some(score) = exact_kw.max(by_kw).max(by_name).max(by_text) {
                hits.push(hit(i, score));
            }
        }
        hits.sort_by(|a, b| b.score.cmp(&a.score).then(index(a.source).cmp(&index(b.source))));
        hits
    }

    /// The positions of the characters `text` (a query, parsed as `rank` parses it) matches in
    /// `name`, sorted and each once: none when it does not match. nucleo counts graphemes: a name
    /// with one of several characters (a decomposed `é`) gets none rather than misplaced ones.
    pub fn marks(&mut self, text: &str, name: &str) -> Vec<u32> {
        let pattern = Pattern::parse(text, CaseMatching::Smart, Normalization::Smart);
        let mut out = Vec::new();
        let haystack = Utf32Str::new(name, &mut self.buf);
        if haystack.len() != name.chars().count() || pattern.indices(haystack, &mut self.matcher, &mut out).is_none() {
            out.clear();
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}
