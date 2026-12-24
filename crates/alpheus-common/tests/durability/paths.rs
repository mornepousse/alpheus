//! F2: every path a comment cites and every relative Markdown link exists, anchors included.

use super::helpers::{anchors, comments, files_with, markdown_links, root};
use std::path::{Component, Path, PathBuf};

/// Archives and wiki-style pages: neither a source nor a target of the rule. F1 keeps code from
/// citing the first two.
const SKIPPED: [&str; 3] = ["docs/superpowers", "docs/history", "docs/wiki"];

fn skipped(path: &Path) -> bool {
    SKIPPED.iter().any(|s| path.starts_with(s))
}

/// The `docs/…` and `crates/…` paths of one line of comment. A path is a run of letters, digits
/// and `_ . -  /`, and starts where the previous char is none of those; a trailing dot or dash
/// belongs to the sentence. A path cut short by a placeholder (`docs/features/<page>.md`,
/// `crates/*/src`, `docs/…`) is the folder it names.
pub fn cited(line: &str) -> Vec<String> {
    let path_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '/');
    let mut out = Vec::new();
    for start in ["docs/", "crates/"] {
        for (p, _) in line.match_indices(start) {
            if line[..p].chars().next_back().is_some_and(|c| path_char(c) || c == '~') {
                continue;
            }
            let rest = &line[p..];
            let end = rest.find(|c: char| !path_char(c)).unwrap_or(rest.len());
            let mut path = &rest[..end];
            if rest[end..].starts_with(['<', '*', '{', '[', '…', '$']) {
                path = &path[..path.rfind('/').map_or(0, |s| s + 1)];
            }
            let path = path.trim_end_matches(['.', '-']);
            if !path.is_empty() {
                out.push(path.to_string());
            }
        }
    }
    out
}

/// The cited paths of a source's comments that do not exist under `root`: `(line, path)`.
pub fn missing_in_comments(root: &Path, source: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (line, text) in comments(source) {
        for path in cited(&text) {
            if !skipped(Path::new(&path)) && !root.join(&path).exists() {
                out.push((line, path));
            }
        }
    }
    out
}

/// `a/b/../c` as `a/c`, without touching the disk.
fn normalized(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// The links of `text` (the Markdown file `file`, a path under `root`) that lead nowhere: the
/// line, the link, and why. External links are skipped; a link to an anchor is checked against the
/// headings of the target (GitHub's slugs).
pub fn dead_links(root: &Path, file: &Path, text: &str) -> Vec<(usize, String, &'static str)> {
    let mut out = Vec::new();
    for (line, link) in markdown_links(text) {
        if link.contains("://") || link.starts_with("mailto:") {
            continue;
        }
        let (target, fragment) = link.split_once('#').unwrap_or((&link, ""));
        let resolved =
            if target.is_empty() { file.to_path_buf() } else { normalized(&file.parent().unwrap_or_else(|| Path::new("")).join(target)) };
        let relative = resolved.strip_prefix(normalized(root)).unwrap_or(&resolved);
        if skipped(relative) {
            continue;
        }
        if !resolved.exists() {
            out.push((line, link, "no such file"));
        } else if !fragment.is_empty() && resolved.extension().is_some_and(|e| e == "md") {
            let theirs = std::fs::read_to_string(&resolved).unwrap_or_default();
            if !anchors(&theirs).iter().any(|a| a == &fragment.to_lowercase()) {
                out.push((line, link, "no such heading"));
            }
        }
    }
    out
}

#[test]
fn cited_paths_exist() {
    let root = root();
    let mut dead = Vec::new();
    let mut read = 0;
    for f in files_with(&root.join("crates"), "rs") {
        read += 1;
        let source = std::fs::read_to_string(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for (line, path) in missing_in_comments(&root, &source) {
            dead.push(format!("{}:{line}: {path}", f.strip_prefix(&root).unwrap_or(&f).display()));
        }
    }
    assert!(read > 300, "the sources were not found ({read})");
    let mut docs: Vec<PathBuf> = files_with(&root.join("docs"), "md");
    docs.extend(["README.md", "AGENTS.md", "CONTRIBUTING.md"].map(|n| root.join(n)));
    let mut checked = 0;
    for f in docs {
        let relative = f.strip_prefix(&root).unwrap_or(&f);
        if skipped(relative) {
            continue;
        }
        checked += 1;
        let text = std::fs::read_to_string(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for (line, link, why) in dead_links(&root, &f, &text) {
            dead.push(format!("{}:{line}: ({link}) {why}", relative.display()));
        }
    }
    assert!(checked > 20, "the documents were not found ({checked})");
    assert!(dead.is_empty(), "a path or a link leads nowhere:\n{}", dead.join("\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(tag: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("alpheus-durability-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (name, text) in files {
            let p = dir.join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        dir
    }

    #[test]
    fn paths_are_read_out_of_prose() {
        assert_eq!(cited("// see docs/features/lock.md, and (crates/a-b/src/x.rs)."), ["docs/features/lock.md", "crates/a-b/src/x.rs"]);
        assert_eq!(cited("// docs/features/<page>.md and crates/*/src and docs/…"), ["docs/features/", "docs/", "crates/"]);
        assert!(cited("// ../docs/x.md and ~/docs/y and mydocs/z").is_empty());
    }

    #[test]
    fn a_comment_citing_a_missing_path_is_found() {
        let root = tree("comment", &[("docs/real.md", "# t\n"), ("crates/a/src/lib.rs", "")]);
        let source = "// docs/real.md is there\n// docs/gone.md is not\n/// crates/a/src/lib.rs, crates/a/src/nope.rs\nlet s = \"docs/str.md\";\n// docs/history/old.md is an archive\n";
        assert_eq!(missing_in_comments(&root, source), vec![(2, "docs/gone.md".to_string()), (3, "crates/a/src/nope.rs".to_string())]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_dead_link_or_anchor_is_found() {
        let root = tree(
            "links",
            &[
                (
                    "docs/a.md",
                    "# A\n[ok](b.md) [file](missing.md) [heading](b.md#the-dnd-file--you) [bad](b.md#nope) [self](#a) [badself](#z)\n[web](https://x.org/y) [arch](superpowers/x.md) [up](../README.md)\n",
                ),
                ("docs/b.md", "# The `dnd` file & you\n"),
                ("README.md", "# R\n"),
            ],
        );
        let a = root.join("docs/a.md");
        let text = std::fs::read_to_string(&a).unwrap();
        assert_eq!(
            dead_links(&root, &a, &text),
            vec![
                (2, "missing.md".to_string(), "no such file"),
                (2, "b.md#nope".to_string(), "no such heading"),
                (2, "#z".to_string(), "no such heading")
            ]
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_archive_is_skipped_whatever_the_roots_spelling() {
        let tree = tree("dotdot", &[("docs/a.md", "[arch](superpowers/audits/x.md) [dead](gone.md)\n"), ("sub/keep", "")]);
        let spelled = tree.join("sub/..");
        let a = tree.join("docs/a.md");
        let text = std::fs::read_to_string(&a).unwrap();
        assert_eq!(dead_links(&spelled, &a, &text), vec![(1, "gone.md".to_string(), "no such file")]);
        let _ = std::fs::remove_dir_all(tree);
    }
}
