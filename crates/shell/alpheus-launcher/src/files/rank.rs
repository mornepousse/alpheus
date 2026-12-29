//! Ranking the recent files: the Files mode's list.

use crate::matching::hit::Hit;
use crate::matching::ranker::{MAX_RESULTS, Ranker};
use crate::matching::source::Source;
use alpheus_launcher_kit::files::recent_file::RecentFile;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};

/// Most file rows All mixes in.
const IN_ALL: usize = 3;

impl Ranker {
    /// The Files mode: `files` in their order (newest first) for a blank `text`, else the files
    /// whose name matches (fuzzy, smart case), best score first, ties by index, so by recency. The
    /// folder holding a file is never matched, and a file has no frecency. At most `MAX_RESULTS`.
    pub fn rank_files(&mut self, text: &str, files: &[RecentFile]) -> Vec<Hit> {
        let pattern = Pattern::parse(text, CaseMatching::Smart, Normalization::Smart);
        let hit = |i, score| Hit { source: Source::File(i), score, frecency: 0 };
        if pattern.atoms.is_empty() {
            return (0..files.len().min(MAX_RESULTS)).map(|i| hit(i, 0)).collect();
        }
        let mut hits: Vec<(usize, u32)> =
            files.iter().enumerate().filter_map(|(i, f)| self.score(&pattern, f.name()).map(|s| (i, s))).collect();
        hits.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        hits.truncate(MAX_RESULTS);
        hits.into_iter().map(|(i, s)| hit(i, s)).collect()
    }
}

/// Whether every whitespace-separated word of `needle` is a prefix of the whole `name` or of one of
/// its words (its runs of alphanumeric characters), both folded to lowercase. A blank needle is false.
/// This, not a fuzzy match, is what lets a file into All: a stray subsequence never lists one.
pub fn word_prefix_match(name: &str, needle: &str) -> bool {
    let name = name.to_lowercase();
    let needle = needle.to_lowercase();
    if needle.trim().is_empty() {
        return false;
    }
    needle.split_whitespace().all(|word| name.starts_with(word) || name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(word)))
}

/// All's files: with a query of at least 2 characters, the first `IN_ALL` files (list order, newest
/// first) whose name passes `word_prefix_match` go in after the third result (at the end when there
/// are fewer), the list still capped at `MAX_RESULTS`. The calculator row is not among the regular
/// results: it goes in front afterwards.
pub fn mix_into_all(results: &mut Vec<Hit>, files: &[RecentFile], query: &str) {
    if query.trim().chars().count() < 2 {
        return;
    }
    let hits: Vec<Hit> = files
        .iter()
        .enumerate()
        .filter(|(_, f)| word_prefix_match(f.name(), query))
        .take(IN_ALL)
        .map(|(i, _)| Hit { source: Source::File(i), score: 0, frecency: 0 })
        .collect();
    let at = results.len().min(3);
    results.splice(at..at, hits);
    results.truncate(MAX_RESULTS);
}
