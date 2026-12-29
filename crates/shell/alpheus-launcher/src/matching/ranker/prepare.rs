//! The helpers of `Prepared::new`: frecency, name order, empty-query order, the class index.

use super::id_and_last;
use crate::matching::query::Query;
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use alpheus_launcher_kit::usage::keys::source_id;
use std::borrow::Cow;
use std::collections::HashMap;

/// Each entry's frecency, from the history's `"source:<name>:<line>"` ids: the map is built only when
/// there are entries, and a key formatted only when the history holds any source id at all.
pub(super) fn entry_frecency(q: &Query) -> Vec<u32> {
    if q.entries.is_empty() {
        return Vec::new();
    }
    let map = q.history.source_frecency(q.now);
    if map.is_empty() {
        return vec![0; q.entries.len()];
    }
    q.entries
        .iter()
        .map(|e| q.entry_sources.get(e.source).and_then(|s| map.get(source_id(&s.name, &e.line).as_str()).copied()).unwrap_or(0))
        .collect()
}

/// Each tool row's frecency, from the history's "tool:" ids: the map is built only when there are
/// rows, and a key looked up only for a row that has one.
pub(super) fn tool_frecency(q: &Query) -> Vec<u32> {
    if q.tools.is_empty() {
        return Vec::new();
    }
    let map = q.history.tool_frecency(q.now);
    q.tools.iter().map(|t| if t.key.is_empty() { 0 } else { map.get(t.key.as_str()).copied().unwrap_or(0) }).collect()
}

/// Position of each of the `len` items (named by `name`) in case-insensitive name order,
/// ties broken by index: computed once per `Prepared` so sorting compares two `u32`s instead
/// of calling `cmp_ci` on every comparison. The fold key is also computed only once per item
/// (`sort_unstable_by` on a `(key, index)` pair, not `cmp_ci` recomputed at every comparison a
/// plain `sort_by` would make) and borrows rather than allocates whenever a name already has
/// no uppercase letter (most commands): for a 20,000-command catalog the difference is an
/// order of magnitude (measured: ≈ 35 ms down to ≈ 1.6 ms, release; see the task's perf report).
pub(super) fn name_ranks<'a>(len: usize, name: impl Fn(usize) -> &'a str) -> Vec<u32> {
    let mut keyed: Vec<(Cow<'a, str>, u32)> = (0..len).map(|i| (fold_cow(name(i)), i as u32)).collect();
    keyed.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut rank = vec![0u32; len];
    for (r, (_, i)) in keyed.into_iter().enumerate() {
        rank[i as usize] = r as u32;
    }
    rank
}

/// `fold_key`, but borrowing instead of allocating when `s` has no uppercase letter to fold
/// (a plain command name, most of the time): the allocation that a 20,000-item sort can't
/// amortize away, skipped for the common case instead.
fn fold_cow(s: &str) -> Cow<'_, str> {
    // Every byte ASCII (so no accent can be hiding in a multi-byte sequence) and already
    // lower: nothing folding would change.
    if s.bytes().all(|b| b.is_ascii() && !b.is_ascii_uppercase()) { Cow::Borrowed(s) } else { Cow::Owned(fold_key(s)) }
}

/// Indices `0..len`, ordered as an empty query lists them: frecency descending, then name,
/// then index. Built once per catalog (`Prepared`): an empty-query keystroke then costs
/// O(results shown), not a fresh O(n log n) sort.
pub(super) fn order_by_frecency(len: usize, frecency: &[u32], name_rank: &[u32]) -> Vec<u32> {
    let mut order: Vec<u32> = (0..len as u32).collect();
    // Unstable: fine, since (frecency, name_rank, index) is already a strict total order (the
    // index on its own tells any two elements apart) — one less pass than a stable sort needs.
    order.sort_unstable_by(|&a, &b| {
        frecency[b as usize].cmp(&frecency[a as usize]).then(name_rank[a as usize].cmp(&name_rank[b as usize])).then(a.cmp(&b))
    });
    order
}

/// Lower-folded id / last dot-segment / StartupWMClass / program → first app with that key, in
/// app order (first match wins, as `app_for_window`'s `position` would find). Built once per
/// catalog (apps alone), reused for every window and across a window-only refresh.
pub(super) fn build_class_index(apps: &[DesktopEntry], programs: &[Option<String>]) -> HashMap<String, usize> {
    let mut index = HashMap::new();
    let mut keys: Vec<&str> = Vec::with_capacity(4);
    for (i, e) in apps.iter().enumerate() {
        let (id, last) = id_and_last(&e.id);
        keys.clear();
        keys.extend(e.startup_wm_class.as_deref());
        keys.push(id);
        keys.push(last);
        keys.extend(programs[i].as_deref());
        // id and its last dot-segment are often the same string (no dots in the id, the
        // common case): fold and insert each distinct key once, not up to four times.
        keys.sort_unstable();
        keys.dedup();
        for key in &keys {
            index.entry(fold_key(key)).or_insert(i);
        }
    }
    index
}

/// Case folded the way `cmp_ci` compares (full Unicode, not just ASCII), as an owned `String`
/// fit for a sort key or a `HashMap`, not just a comparator. The common case (an ASCII
/// command or id) takes the much cheaper byte-wise lowercasing; `char::to_lowercase` maps
/// every ASCII letter to itself, so the two agree whenever `s.is_ascii()`.
fn fold_key(s: &str) -> String {
    if s.is_ascii() { s.to_ascii_lowercase() } else { s.chars().flat_map(char::to_lowercase).collect() }
}

pub(super) fn lookup_class(index: &HashMap<String, usize>, class: &str) -> Option<usize> {
    if class.is_empty() {
        return None;
    }
    index.get(&fold_key(class)).copied()
}
