//! Pure per-note summary metadata: `#tags`, checklist progress, one-line preview, and checked-item
//! cleanup for the contextual actions palette.
//!
//! Never: panic, log, or touch the disk.
//! See: docs/features/notes.md

use crate::text::box_at::box_of;
use crate::text::lists::checklist_counts;
use crate::text::spans::{InlineKind, in_code_fence, inline_spans};

/// Maximum distinct tags kept per note summary.
pub const MAX_TAGS: usize = 16;

/// Lightweight summary of a note's text for the sidebar and smart filters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoteMeta {
    pub preview: String,
    pub tags: Vec<String>,
    pub open_tasks: usize,
    pub done_tasks: usize,
}

/// Extracts summary metadata from `text`: checklist counts, unique lowercase `#tags`, and a
/// one-line body preview (the first non-empty line after the title line).
pub fn summarize(text: &str) -> NoteMeta {
    let (done_tasks, total) = checklist_counts(text);
    let open_tasks = total.saturating_sub(done_tasks);
    let tags = extract_tags(text);
    let preview = preview_line(text);
    NoteMeta { preview, tags, open_tasks, done_tasks }
}

/// Unique lowercase tags found in `text` (without the leading `#`), skipping fenced code blocks,
/// in order of first appearance, capped at `MAX_TAGS`.
pub fn extract_tags(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut offset = 0usize;
    for line in text.split('\n') {
        if !in_code_fence(text, offset) {
            for sp in inline_spans(line, offset) {
                if sp.kind != InlineKind::Tag {
                    continue;
                }
                let raw = text.get(sp.range).unwrap_or("");
                let tag = raw.strip_prefix('#').unwrap_or(raw).to_lowercase();
                if !tag.is_empty() && !out.iter().any(|existing| existing == &tag) {
                    out.push(tag);
                    if out.len() >= MAX_TAGS {
                        return out;
                    }
                }
            }
        }
        offset = offset.saturating_add(line.len()).saturating_add(1);
    }
    out
}

/// Hierarchical tag matching: `#dev` matches `#dev` and `#dev/rust`, never `#devops`.
pub fn tag_matches(note_tag: &str, query_tag: &str) -> bool {
    let q = query_tag.strip_prefix('#').unwrap_or(query_tag).to_lowercase();
    if q.is_empty() {
        return false;
    }
    let t = note_tag.strip_prefix('#').unwrap_or(note_tag).to_lowercase();
    if t == q {
        return true;
    }
    t.strip_prefix(q.as_str()).is_some_and(|rest| rest.starts_with('/'))
}

/// First non-blank body line *after* the title line (the first non-blank line used for the tab
/// name), stripped of leading markdown/list marks. Empty when the note has at most one line.
pub fn preview_line(text: &str) -> String {
    let mut seen_title = false;
    for line in text.split('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !seen_title {
            seen_title = true;
            continue;
        }
        let stripped = strip_preview_prefix(trimmed);
        if !stripped.is_empty() {
            return stripped.to_string();
        }
    }
    String::new()
}

/// Strips one leading markdown/checklist/bullet prefix for a cleaner sidebar preview line.
fn strip_preview_prefix(line: &str) -> &str {
    const PREFIXES: [&str; 8] = ["### ", "## ", "# ", "- ", "* ", "> ", "// ", "! "];
    if let Some(b) = box_of(line) {
        return line.get(b.start + 4..).unwrap_or("").trim();
    }
    for prefix in PREFIXES {
        if let Some(rest) = line.strip_prefix(prefix) {
            return rest.trim();
        }
    }
    line
}

/// Removes every checked checklist item (`[x] ` / `[X] `) and any more-deeply-indented child lines
/// immediately following it. Returns `None` if no checked item exists.
pub fn remove_checked_items(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut kept: Vec<&str> = Vec::with_capacity(lines.len());
    let mut removed = false;
    let mut i = 0usize;
    while let Some(&line) = lines.get(i) {
        let is_checked = box_of(line).is_some_and(|b| b.ticked);
        if is_checked {
            removed = true;
            let parent_indent = leading_spaces(line);
            i += 1;
            while let Some(&child) = lines.get(i) {
                if !child.trim().is_empty() && leading_spaces(child) > parent_indent {
                    i += 1;
                } else {
                    break;
                }
            }
            continue;
        }
        kept.push(line);
        i += 1;
    }
    if !removed {
        return None;
    }
    Some(kept.join("\n"))
}

fn leading_spaces(line: &str) -> usize {
    line.bytes().take_while(|b| *b == b' ').count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarize_extracts_tags_counts_and_preview() {
        let text = "# Sprint plan\n[ ] Ship #dev/rust notes\n[x] Write tests #dev #dev/rust\n```\n#ignored_in_code\n```\n#perso";
        let meta = summarize(text);
        assert_eq!(meta.open_tasks, 1);
        assert_eq!(meta.done_tasks, 1);
        assert_eq!(meta.tags, vec!["dev/rust", "dev", "perso"]);
        assert_eq!(meta.preview, "Ship #dev/rust notes");
    }

    #[test]
    fn tag_matches_handles_hierarchy_without_false_prefix() {
        assert!(tag_matches("dev/rust", "dev"));
        assert!(tag_matches("dev/rust", "#DEV"));
        assert!(tag_matches("dev/rust", "dev/rust"));
        assert!(!tag_matches("devops", "dev"));
        assert!(!tag_matches("dev", ""));
    }

    #[test]
    fn remove_checked_items_drops_checked_and_indented_children() {
        let text = "# Tasks\n[ ] Keep me\n[x] Done parent\n    indented detail\n    [ ] nested note\n[ ] Also keep";
        assert_eq!(remove_checked_items(text).as_deref(), Some("# Tasks\n[ ] Keep me\n[ ] Also keep"));
        assert_eq!(remove_checked_items("[ ] Only open"), None);
    }
}
