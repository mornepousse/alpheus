//! F8: `docs/measurements.md` is a document of today, not a work log.

use super::helpers::root;

/// What is wrong with the document: `(line, what)`.
pub fn faults(doc: &str) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    let mut latest = false;
    let mut fenced = false;
    for (i, line) in doc.lines().enumerate() {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && line.starts_with('#') {
            latest = line.trim_start_matches('#').trim() == "Latest delivery";
            if names_a_task(line) {
                out.push((i + 1, "a heading names a task or a lot"));
            }
        }
        if !latest && line.to_lowercase().contains("vs. the delivery before this one") {
            out.push((i + 1, "a figure against the delivery before it, outside \"Latest delivery\""));
        }
    }
    out
}

/// Whether a heading carries `Task <n>`, `Lot <n>` or `plan, Task`.
fn names_a_task(heading: &str) -> bool {
    let numbered = |word: &str| {
        heading.match_indices(word).any(|(p, _)| {
            let before_ok = !heading[..p].ends_with(|c: char| c.is_alphanumeric());
            before_ok && heading[p + word.len()..].starts_with(|c: char| c.is_ascii_digit())
        })
    };
    numbered("Task ") || numbered("Lot ") || heading.contains("plan, Task")
}

#[test]
fn measurements_stay_current() {
    let text = std::fs::read_to_string(root().join("docs/measurements.md")).expect("docs/measurements.md");
    let found = faults(&text);
    assert!(found.is_empty(), "docs/measurements.md is a work log in places: {found:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_or_lot_heading_is_found() {
        assert_eq!(faults("### Latest delivery\n## Lot 4 figures\n").len(), 1);
        assert_eq!(faults("### X (plan, Task 3)\n### Task 12\n").len(), 2);
        assert_eq!(faults("### Pilot 4\n### Slot machine\n### Parts\n"), []);
    }

    #[test]
    fn the_comparison_is_the_latest_deliverys_alone() {
        let doc = "### Latest delivery\n+1 KB vs. the delivery before this one\n### Other\n+2 KB vs. the delivery before this one\n";
        assert_eq!(faults(doc), [(4, "a figure against the delivery before it, outside \"Latest delivery\"")]);
    }
}
