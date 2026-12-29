//! `ToolHitRow`, one candidate of the Tools search, and the order of the choices after their entry.

use crate::matching::hit::Hit;
use crate::matching::source::Source;

/// One candidate of the Tools search: an entry (or `Entry · Choice`), the text its category adds,
/// and its history key (empty: nothing to rank by frecency, a category or a dynamic choice).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolHitRow {
    pub name: String,
    /// `<category> <name>`, or empty without a category: scored only when the name itself missed.
    pub path_text: String,
    pub key: String,
    /// A choice of the flat search: the index of its entry's row in the same list and the choice's
    /// index among the entry's. The Tools search keeps it right after its entry (`group_choices`),
    /// the panel's folds it into its entry (`group_by_category`).
    pub parent: Option<(usize, usize)>,
    /// Its category (an index into the catalog's), none for a root entry: the panel's search
    /// groups by it.
    pub category: Option<usize>,
}

/// The Tools search's hits with each choice moved right after its entry when the entry is among
/// them, the choices of one entry in their own order; a choice whose entry missed keeps its place.
pub fn group_choices(ranked: Vec<Hit>, tools: &[ToolHitRow]) -> Vec<Hit> {
    let parent = |h: &Hit| match h.source {
        Source::Tool(i) => tools.get(i).and_then(|t| t.parent).map(|(p, _)| p),
        _ => None,
    };
    if !ranked.iter().any(|h| parent(h).is_some()) {
        return ranked;
    }
    // The rank of each entry among the hits: a choice sorts on its entry's, after it.
    let mut rank_of = vec![None; tools.len()];
    for (r, h) in ranked.iter().enumerate() {
        if let Source::Tool(i) = h.source
            && let Some(slot) = rank_of.get_mut(i)
        {
            *slot = Some(r);
        }
    }
    let mut keyed: Vec<((usize, bool, usize), Hit)> = ranked
        .into_iter()
        .enumerate()
        .map(|(r, h)| match parent(&h).and_then(|p| rank_of.get(p).copied().flatten()) {
            Some(anchor) => ((anchor, true, r), h),
            None => ((r, false, r), h),
        })
        .collect();
    keyed.sort_unstable_by_key(|(k, _)| *k);
    keyed.into_iter().map(|(_, h)| h).collect()
}
