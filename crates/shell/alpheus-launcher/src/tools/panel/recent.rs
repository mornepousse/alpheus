//! The tools run last, from the launcher's history.

use crate::tools::catalog::Catalog;
use crate::tools::catalog::choices::Choices;

/// How many tools the All tab's Recent section holds at most.
pub const RECENT_MAX: usize = 4;

/// The entry a history key names: its own key, or one of its fixed choices' (`<key>/<choice>`).
fn entry_of(catalog: &Catalog, key: &str) -> Option<usize> {
    catalog.entries.iter().position(|e| e.key == key).or_else(|| {
        catalog.entries.iter().position(|e| {
            matches!(e.choices, Choices::Fixed(_)) && key.strip_prefix(e.key.as_str()).is_some_and(|rest| rest.starts_with('/'))
        })
    })
}

/// The Recent section: the first `n` distinct entries `keys` (the launcher's history keys, newest
/// first) name that still show, ready, and are not pinned. A key of no shown entry, or of a dim one, is skipped.
pub fn recent_entries(catalog: &Catalog, keys: &[String], n: usize) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for key in keys {
        if out.len() >= n {
            break;
        }
        if let Some(e) = entry_of(catalog, key)
            && !out.contains(&e)
            && !catalog.is_pinned(e)
            && catalog.entries.get(e).is_some_and(|x| x.blocked.is_none())
        {
            out.push(e);
        }
    }
    out
}
