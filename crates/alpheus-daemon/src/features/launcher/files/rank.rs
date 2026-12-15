//! Ranking the recent files: the Files mode's list.

use crate::features::launcher::files::RecentFile;
use crate::features::launcher::matching::{Hit, MAX_RESULTS, Ranker, Source};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};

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

#[cfg(test)]
pub(crate) mod tests;
