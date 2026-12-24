//! `ToolGroups`, the Super+X panel's search results grouped by category, with the chip each hit picks.

use crate::matching::hit::Hit;
use crate::matching::source::Source;
use crate::matching::tool_hit_row::ToolHitRow;

/// The Super+X panel's search results: one hit per entry, grouped by category, and the choice a
/// hit picked for each entry it names, (entry row, choice).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolGroups {
    pub hits: Vec<Hit>,
    pub chips: Vec<(usize, usize)>,
}

/// The panel's search (docs/features/tools-menu.md, "The command panel"): the Tools search's
/// `ranked` hits with each choice folded into its entry, each entry once where its best hit ranks;
/// then grouped by category, the groups in the order of their best hit, the entries of a group in
/// rank order. A choice picks its chip, the best-ranked one of its entry, only when `found` (the
/// query, `holds_every_word`) finds the choice's own text: a hit on `Entry · choice` that needs the
/// entry's name (`sh` across `Network scan · Host…`) picks nothing.
pub fn group_by_category(ranked: &[Hit], tools: &[ToolHitRow], mut found: impl FnMut(&str) -> bool) -> ToolGroups {
    let tool = |h: &Hit| match h.source {
        Source::Tool(i) => tools.get(i).map(|t| (i, t)),
        _ => None,
    };
    let mut seen = vec![false; tools.len()];
    let mut entries: Vec<(Option<usize>, Hit)> = Vec::new();
    let mut chips = Vec::new();
    for h in ranked {
        let Some((i, t)) = tool(h) else { continue };
        let row = t.parent.map_or(i, |(p, _)| p);
        if let Some((p, k)) = t.parent
            && !chips.iter().any(|&(e, _)| e == p)
            && choice_text(t, tools.get(p)).is_some_and(&mut found)
        {
            chips.push((p, k));
        }
        if let Some(done) = seen.get_mut(row)
            && !*done
        {
            *done = true;
            entries.push((tools.get(row).and_then(|t| t.category), Hit { source: Source::Tool(row), ..*h }));
        }
    }
    // Groups in the order their first entry comes: the order of their best hit.
    let mut groups: Vec<Option<usize>> = Vec::new();
    for (c, _) in &entries {
        if !groups.contains(c) {
            groups.push(*c);
        }
    }
    let hits = groups.iter().flat_map(|g| entries.iter().filter(move |(c, _)| c == g).map(|(_, h)| *h)).collect();
    ToolGroups { hits, chips }
}

/// Whether `query` has a word and each of its words is in `text` as it stands, whatever the case:
/// what picks a chip (a fuzzy match scattered over a choice would pick one the user did not name).
pub fn holds_every_word(query: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    let mut words = query.split_whitespace().peekable();
    words.peek().is_some() && words.all(|w| text.contains(&w.to_lowercase()))
}

/// A choice row's own text: its name past its entry's and the ` · ` the flat search joins them with
/// (`ToolsState::build_flat`).
fn choice_text<'a>(choice: &'a ToolHitRow, entry: Option<&ToolHitRow>) -> Option<&'a str> {
    choice.name.strip_prefix(entry?.name.as_str())?.strip_prefix(" · ")
}
