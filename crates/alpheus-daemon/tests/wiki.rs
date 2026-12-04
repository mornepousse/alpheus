//! The configuration wiki (`docs/wiki/`): every example loads with the loader of its file.

use alpheus_common::config::Config;
use alpheus_common::theme::settings::parse_settings;
use alpheus_daemon::config::BarConfig;
use alpheus_daemon::launcher::config::LauncherConfig;
use std::path::{Path, PathBuf};

const KINDS: [&str; 4] = ["bar", "launcher", "theme", "config"];

fn wiki_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/wiki")
}

/// `"minimal-bar.bar.toml"` → `"bar"`.
fn second_extension(name: &str) -> &str {
    let stem = name.strip_suffix(".toml").unwrap_or(name);
    stem.rsplit_once('.').map_or("", |(_, ext)| ext)
}

/// Every file of `examples/`, sorted by name; anything but a regular `*.<kind>.toml` is a panic, so
/// that a stray file is never silently skipped.
fn examples() -> Vec<(String, String)> {
    let dir = wiki_dir().join("examples");
    let mut list = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type().unwrap();
        assert!(kind.is_file(), "examples/{name}: not a regular file");
        assert!(
            name.ends_with(".toml") && KINDS.contains(&second_extension(&name)),
            "examples/{name}: expected <recipe>-<variant>.<bar|launcher|theme|config>.toml"
        );
        list.push((name, std::fs::read_to_string(entry.path()).unwrap()));
    }
    list.sort();
    list
}

/// The warnings the loader of `kind` gives for the file at `path`.
fn warnings_of(kind: &str, path: &Path) -> Result<Vec<String>, String> {
    match kind {
        "bar" => Ok(BarConfig::load(path).1.into_iter().collect()),
        "launcher" => {
            let mut w: Vec<String> = LauncherConfig::load(path).1.into_iter().collect();
            if w.is_empty() {
                // `load` hides the notes of a file it trims: read them from the text.
                let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
                if let Ok(c) = LauncherConfig::from_text(&text) {
                    w.extend(c.notes);
                }
            }
            Ok(w)
        }
        "theme" => {
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            Ok(parse_settings(&text).1)
        }
        "config" => Ok(Config::load(path).1.into_iter().collect()),
        other => Err(format!("unknown configuration file kind `{other}`")),
    }
}

#[test]
fn every_example_loads_without_a_warning() {
    let list = examples();
    assert!(!list.is_empty(), "docs/wiki/examples/ holds no example");
    for (name, _) in &list {
        let kind = second_extension(name);
        let w = warnings_of(kind, &wiki_dir().join("examples").join(name)).unwrap();
        assert!(w.is_empty(), "{name}: {w:?}");
    }
}

#[test]
fn an_unknown_second_extension_is_refused() {
    assert!(warnings_of("displays", Path::new("x")).is_err());
    assert!(warnings_of("toml", Path::new("x")).is_err());
}

/// The Markdown pages of `docs/wiki/`, sorted by file name.
fn pages() -> Vec<(String, String)> {
    let mut list = Vec::new();
    for entry in std::fs::read_dir(wiki_dir()).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".md") {
            list.push((name, std::fs::read_to_string(entry.path()).unwrap()));
        }
    }
    list.sort();
    list
}

/// The info string of every fence opener of `text` (the text after the three backticks, as
/// written), outside any open fence. A fence closes on a line that is exactly three backticks.
fn fence_openers(text: &str) -> Vec<&str> {
    let mut tags = Vec::new();
    let mut open = false;
    for line in text.lines() {
        if open {
            open = line != "```";
        } else if let Some(tag) = line.strip_prefix("```") {
            tags.push(tag);
            open = true;
        }
    }
    tags
}

/// The contents of the fences opened by a line that is exactly "```toml", each ending in a newline.
fn toml_blocks(text: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    let mut other = false;
    for line in text.lines() {
        if let Some(block) = current.as_mut() {
            if line == "```" {
                blocks.push(current.take().unwrap());
            } else {
                block.push_str(line);
                block.push('\n');
            }
        } else if other {
            other = line != "```";
        } else if line == "```toml" {
            current = Some(String::new());
        } else if line.starts_with("```") {
            other = true;
        }
    }
    blocks
}

#[test]
fn every_toml_block_is_an_example_and_every_example_is_shown() {
    let files: Vec<(String, String)> =
        examples().into_iter().map(|(name, text)| (name, format!("{}\n", text.trim_end_matches('\n')))).collect();
    let mut shown = vec![false; files.len()];
    for (page, text) in pages() {
        for block in toml_blocks(&text) {
            match files.iter().position(|(_, f)| *f == block) {
                Some(i) => shown[i] = true,
                None => panic!("{page}: a toml block is no example file (first line: {:?})", block.lines().next().unwrap_or("")),
            }
        }
    }
    for ((name, _), shown) in files.iter().zip(&shown) {
        assert!(shown, "examples/{name} appears in no page");
    }
}

#[test]
fn fence_tags_are_exact() {
    for (page, text) in pages() {
        for tag in fence_openers(&text) {
            let lower = tag.trim().to_lowercase();
            assert!(
                !lower.starts_with("toml") || tag == "toml",
                "{page}: fence tagged {tag:?} would escape the pairing; use exactly ```toml"
            );
        }
    }
}

#[test]
fn toml_blocks_reads_only_toml_fences() {
    let t = "a\n```toml\nx = 1\n```\n```sh\ny\n```\n```toml\n[s]\nk = 2\n```\n";
    assert_eq!(toml_blocks(t), vec!["x = 1\n".to_string(), "[s]\nk = 2\n".to_string()]);
}

#[test]
fn fence_openers_skip_the_inside_of_a_fence() {
    let t = "```sh\n```toml\n```\n```TOML\nx\n```\n";
    assert_eq!(fence_openers(t), vec!["sh", "TOML"]);
}

const REPO_BLOB: &str = "https://github.com/mornepousse/alpheus/blob/main/";

/// The target of every Markdown link `[text](target)` of `text`, in order.
fn link_targets(text: &str) -> Vec<&str> {
    let mut targets = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        rest = &rest[at + 2..];
        if let Some(end) = rest.find(')') {
            targets.push(&rest[..end]);
            rest = &rest[end..];
        }
    }
    targets
}

#[test]
fn link_targets_reads_every_link() {
    assert_eq!(link_targets("[a](Theme) [b](https://x.org) [c](Home#top)"), vec!["Theme", "https://x.org", "Home#top"]);
}

#[test]
fn wiki_links_resolve() {
    let repo = wiki_dir().join("../..");
    for (page, text) in pages() {
        for target in link_targets(&text) {
            if target.starts_with('#') {
                continue;
            }
            let path = target.split('#').next().unwrap();
            if let Some(file) = path.strip_prefix(REPO_BLOB) {
                assert!(repo.join(file).is_file(), "{page}: {target} names no file of the repository");
            } else if path.starts_with("http://") || path.starts_with("https://") {
                continue;
            } else {
                assert!(wiki_dir().join(format!("{path}.md")).is_file(), "{page}: {target} names no wiki page");
            }
        }
    }
}
