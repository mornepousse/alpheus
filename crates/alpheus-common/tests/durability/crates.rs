//! F3: every crate is named where the documents list the crates.

use super::helpers::root;

/// The text between the line equal to `heading` (a `### Crates` is not a `## Crates`) and the next
/// heading of its level.
fn section<'a>(doc: &'a str, heading: &str) -> &'a str {
    let mut offset = 0;
    for line in doc.split_inclusive('\n') {
        offset += line.len();
        if line.trim_end() == heading {
            let body = &doc[offset..];
            return body.find("\n## ").map_or(body, |end| &body[..end]);
        }
    }
    ""
}

/// The crates of `crates` (paths under `crates/`) that AGENTS.md "The code" does not give a
/// `crates/<path>` line, and whose name ARCHITECTURE.md's "Crates" table does not hold in
/// backticks: `(crate, where)`.
pub fn undocumented(crates: &[String], agents: &str, architecture: &str) -> Vec<(String, &'static str)> {
    let code = section(agents, "## The code");
    let table = section(architecture, "## Crates");
    let mut out = Vec::new();
    for name in crates {
        if !code.contains(&format!("`crates/{name}`")) {
            out.push((name.clone(), "AGENTS.md, The code"));
        }
        if !table.contains(&format!("`{}`", name.rsplit('/').next().unwrap_or(name))) {
            out.push((name.clone(), "docs/ARCHITECTURE.md, Crates"));
        }
    }
    out
}

/// Each crate as its path under `crates/`: `<name>`, or `<group>/<name>`.
fn crate_paths(root: &std::path::Path) -> Vec<String> {
    let crates = root.join("crates");
    let below = |dir: &std::path::PathBuf| dir.strip_prefix(&crates).expect("below crates/").to_string_lossy().into_owned();
    super::helpers::crate_dirs(&crates).iter().filter(|d| d.join("Cargo.toml").is_file()).map(below).collect()
}

#[test]
fn every_crate_is_documented() {
    let root = root();
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_else(|e| panic!("{p}: {e}"));
    let crates = crate_paths(&root);
    assert!(crates.len() >= 12, "crates/ was not found ({crates:?})");
    let missing = undocumented(&crates, &read("AGENTS.md"), &read("docs/ARCHITECTURE.md"));
    assert!(missing.is_empty(), "a crate is missing from a document that lists the crates: {missing:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    const AGENTS: &str = "## The code\n\n- `crates/a`: one\n- `crates/a-b`: two\n\n## Commands\n`crates/c` is here\n";
    const ARCH: &str = "## Crates\n\n| `a` | x |\n| `a-b`, `c` | y |\n\n## Rules\n`d`\n";

    fn names(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_documented_crate_passes() {
        assert!(undocumented(&names(&["a", "a-b"]), AGENTS, ARCH).is_empty());
    }

    #[test]
    fn a_prefix_does_not_stand_for_a_crate() {
        // `a` is named, `a-b` is not: neither a prefix nor a longer name counts for the other.
        assert_eq!(
            undocumented(&names(&["a-b"]), "## The code\n- `crates/a`\n", "## Crates\n| `a` |\n"),
            [("a-b".to_string(), "AGENTS.md, The code"), ("a-b".to_string(), "docs/ARCHITECTURE.md, Crates")]
        );
    }

    #[test]
    fn a_name_outside_the_section_does_not_count() {
        assert_eq!(
            undocumented(&names(&["c", "d"]), AGENTS, ARCH),
            [
                ("c".to_string(), "AGENTS.md, The code"),
                ("d".to_string(), "AGENTS.md, The code"),
                ("d".to_string(), "docs/ARCHITECTURE.md, Crates")
            ]
        );
    }

    #[test]
    fn a_deeper_heading_of_the_same_name_is_not_the_section() {
        assert_eq!(section("### Crates\n`a`\n## Crates\n`b`\n## End\n", "## Crates"), "`b`");
        assert_eq!(section("## The codex\n`a`\n", "## The code"), "");
    }
}
