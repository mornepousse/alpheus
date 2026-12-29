//! F8: `docs/measurements.md` is a document of today, not a work log.

use super::helpers::root;

/// What is wrong with the document: `(line, what)`.
pub fn faults(doc: &str) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    let (mut latest, mut latest_level) = (false, 0);
    let mut fenced = false;
    for (i, line) in doc.lines().enumerate() {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && line.starts_with('#') {
            let level = line.chars().take_while(|&c| c == '#').count();
            if line.trim_start_matches('#').trim() == "Latest delivery" {
                latest = true;
                latest_level = level;
            } else if level <= latest_level {
                latest = false;
            }
            if names_a_task(line) {
                out.push((i + 1, "a heading names a task or a lot"));
            }
        }
        let lower = line.to_lowercase();
        if !latest && ["vs. the delivery", "vs. the base"].iter().any(|c| lower.contains(c)) {
            out.push((i + 1, "a figure against the base or the delivery before it, outside \"Latest delivery\""));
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
    fn the_comparison_is_the_latest_delivery_s_alone() {
        let doc = "### Latest delivery\n+1 KB vs. the delivery before this one\n### Other\n+2 KB vs. the delivery before this one\n";
        assert_eq!(faults(doc), [(4, "a figure against the base or the delivery before it, outside \"Latest delivery\"")]);
    }

    #[test]
    fn a_comparison_against_the_base_is_found_and_a_sub_heading_stays_inside() {
        let doc = "### Latest delivery\n#### Detail\n+1 vs. the base\n### Other\n+2 vs. the base before it\n+3 vs. the delivery before\n";
        let lines: Vec<usize> = faults(doc).into_iter().map(|(l, _)| l).collect();
        assert_eq!(lines, [5, 6]);
    }
}
