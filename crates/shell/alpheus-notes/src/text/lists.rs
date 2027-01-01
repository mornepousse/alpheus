//! Checklists and plain-text lists (`- `, `* `, `1. `): counts, stable sorting of checked items,
//! and list-prefix detection for Enter continuation.
//!
//! Never: panic, log, or slice unchecked (only `str::get`).
//! See: docs/features/notes.md

use crate::text::box_at::box_of;

/// Kind of non-checkbox list marker on a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKind {
    /// `- ` or `* `.
    Bullet(char),
    /// `<n>. ` (`1..=9999`).
    Number(u32),
}

/// Detected bullet or numbered list prefix on one logical line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListPrefix {
    /// Leading space count (bytes).
    pub indent: usize,
    /// Byte offset right after the marker and its trailing space.
    pub end: usize,
    pub kind: ListKind,
}

impl ListPrefix {
    /// The next line's prefix on `Enter` (same indent; numbered lists increment by 1).
    pub fn next_marker(self) -> String {
        let pad = " ".repeat(self.indent);
        match self.kind {
            ListKind::Bullet(ch) => format!("{pad}{ch} "),
            ListKind::Number(n) => format!("{pad}{}. ", n.saturating_add(1)),
        }
    }
}

/// Detects `- `, `* `, or `N. ` (`1..=9999`) after leading spaces on `line`.
pub fn list_of(line: &str) -> Option<ListPrefix> {
    if box_of(line).is_some() {
        return None;
    }
    let indent = line.len().saturating_sub(line.trim_start_matches(' ').len());
    let rest = line.get(indent..)?;
    if let Some(ch) = rest.chars().next().filter(|&c| c == '-' || c == '*')
        && rest.get(1..2) == Some(" ")
    {
        return Some(ListPrefix { indent, end: indent + 2, kind: ListKind::Bullet(ch) });
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=4).contains(&digits) && rest.get(digits..digits + 2) == Some(". ") {
        let n = rest.get(..digits)?.parse::<u32>().ok()?;
        if (1..=9999).contains(&n) {
            return Some(ListPrefix { indent, end: indent + digits + 2, kind: ListKind::Number(n) });
        }
    }
    None
}

/// Counts `(done, total)` checklist items (`[x] `/`[X] ` and `[ ] `) across `text`.
pub fn checklist_counts(text: &str) -> (usize, usize) {
    let mut done = 0usize;
    let mut total = 0usize;
    for line in text.split('\n') {
        if let Some(b) = box_of(line) {
            total += 1;
            if b.ticked {
                done += 1;
            }
        }
    }
    (done, total)
}

/// Stably moves checked items (`[x] `/`[X] `) to the bottom of each contiguous checklist block,
/// keeping indented sub-lines attached to their parent item and recursively sorting child blocks.
/// Returns `None` if `text` is already sorted or contains no checklist blocks to change.
pub fn sort_checked(text: &str) -> Option<String> {
    let all: Vec<&str> = text.split('\n').collect();
    let sorted = sort_slice(&all);
    if sorted == all { None } else { Some(sorted.join("\n")) }
}

fn indent_of(line: &str) -> usize {
    line.len().saturating_sub(line.trim_start_matches(' ').len())
}

fn sort_slice<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0usize;
    while let Some(&line) = lines.get(i) {
        let Some(first_box) = box_of(line) else {
            out.push(line);
            i += 1;
            continue;
        };
        let base_indent = first_box.start;
        // Collect a contiguous block of items at `base_indent` (each with its more-indented children).
        let mut unchecked: Vec<Vec<&'a str>> = Vec::new();
        let mut checked: Vec<Vec<&'a str>> = Vec::new();
        while let Some(&cur) = lines.get(i) {
            let Some(b) = box_of(cur).filter(|b| b.start == base_indent) else {
                break;
            };
            let mut group = vec![cur];
            i += 1;
            let mut children = Vec::new();
            while let Some(&next) = lines.get(i) {
                if !next.trim().is_empty() && indent_of(next) > base_indent {
                    children.push(next);
                    i += 1;
                } else {
                    break;
                }
            }
            if !children.is_empty() {
                group.extend(sort_slice(&children));
            }
            if b.ticked {
                checked.push(group);
            } else {
                unchecked.push(group);
            }
        }
        for group in unchecked.into_iter().chain(checked) {
            out.extend(group);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_of_detects_bullets_and_numbers_only() {
        assert_eq!(list_of("- milk"), Some(ListPrefix { indent: 0, end: 2, kind: ListKind::Bullet('-') }));
        assert_eq!(list_of("  * tea"), Some(ListPrefix { indent: 2, end: 4, kind: ListKind::Bullet('*') }));
        assert_eq!(list_of("    12. step"), Some(ListPrefix { indent: 4, end: 8, kind: ListKind::Number(12) }));
        assert_eq!(list_of("12. step").unwrap().next_marker(), "13. ");
        assert_eq!(list_of("-no space"), None);
        assert_eq!(list_of("[ ] box"), None);
        assert_eq!(list_of("0. zero"), None);
    }

    #[test]
    fn checklist_counts_tallies_done_and_total() {
        assert_eq!(checklist_counts("plain\n- item"), (0, 0));
        assert_eq!(checklist_counts("[ ] a\n[x] b\n  [X] c\n[ ] d"), (2, 4));
    }

    #[test]
    fn sort_checked_moves_done_to_bottom_and_keeps_children() {
        let input = "\
# Groceries
[x] apples
    [ ] wash
    [x] bag
[ ] bread
    note: whole wheat
[X] butter
[ ] milk

# Separate block
[x] done 1
[ ] todo 1";
        let want = "\
# Groceries
[ ] bread
    note: whole wheat
[ ] milk
[x] apples
    [ ] wash
    [x] bag
[X] butter

# Separate block
[ ] todo 1
[x] done 1";
        assert_eq!(sort_checked(input).as_deref(), Some(want));
        assert_eq!(sort_checked(want), None, "already sorted");
    }
}
