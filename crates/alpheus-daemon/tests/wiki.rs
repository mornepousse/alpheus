//! The configuration wiki (`docs/wiki/`): every example loads with the loader of its file.

use alpheus_common::config::center::Config;
use alpheus_common::theme::settings::parse_settings;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_config::launcher::launcher_config::LauncherConfig;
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
        if let Err(e) = check_example_name(&name) {
            panic!("examples/{name}: {e}");
        }
        list.push((name, std::fs::read_to_string(entry.path()).unwrap()));
    }
    list.sort();
    list
}

/// `<recipe>-<variant>.<bar|launcher|theme|config>.toml`, the recipe part not empty and not hidden.
fn check_example_name(name: &str) -> Result<(), String> {
    let expected = "expected <recipe>-<variant>.<bar|launcher|theme|config>.toml";
    let kind = second_extension(name);
    let recipe = name.strip_suffix(&format!(".{kind}.toml")).ok_or_else(|| expected.to_string())?;
    if !KINDS.contains(&kind) || recipe.is_empty() || recipe.starts_with('.') {
        return Err(expected.to_string());
    }
    Ok(())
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
        "config" => {
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            if let Some(why) = unchecked_config(&text) {
                return Err(why);
            }
            Ok(Config::load(path).1.into_iter().collect())
        }
        other => Err(format!("unknown configuration file kind `{other}`")),
    }
}

/// What `Config::load` does not check in a control-center example: the key bindings are checked
/// later by the control center's keymap, which this test does not build.
fn unchecked_config(text: &str) -> Option<String> {
    let keys = text.lines().any(|l| {
        let l = l.trim_start();
        l.starts_with("[keys]") || l.starts_with("[keys.")
    });
    keys.then(|| "holds [keys]: the keymap is not checked by this test, keep it out of the examples".to_string())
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

/// The Markdown pages of `docs/wiki/`, sorted by file name. Anything else in the folder is a panic,
/// since the publication workflow copies the folder: only `*.md` files and `examples/` belong there.
fn pages() -> Vec<(String, String)> {
    let mut list = Vec::new();
    for entry in std::fs::read_dir(wiki_dir()).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type().unwrap();
        match wiki_entry(&name, kind.is_dir(), kind.is_file()) {
            Ok(true) => {}
            Ok(false) => continue,
            Err(e) => panic!("docs/wiki/{name}: {e}"),
        }
        list.push((name, std::fs::read_to_string(entry.path()).unwrap()));
    }
    list.sort();
    list
}

/// Whether an entry of `docs/wiki/` is a page (`Ok(true)`), the examples folder (`Ok(false)`), or
/// does not belong there.
fn wiki_entry(name: &str, is_dir: bool, is_file: bool) -> Result<bool, String> {
    if is_dir && name == "examples" {
        Ok(false)
    } else if is_file && name.ends_with(".md") {
        Ok(true)
    } else {
        Err("neither a *.md page nor examples/".to_string())
    }
}

/// A code fence of a page: the text after the opening run as written, and the content lines with
/// the opener's indentation removed (at most that many leading spaces), each ending in a newline.
struct Fence {
    tag: String,
    body: String,
}

/// The fences of `text` as CommonMark reads them: an opener is a line, possibly indented, made of a
/// run of three or more backticks or tildes then the tag; it closes only on a line made of the same
/// character, at least as long, and nothing else. A fence still open at the end is an error.
fn fences(text: &str) -> Result<Vec<Fence>, String> {
    scan(text).map(|(fences, _)| fences)
}

/// The fences of `text` (see `fences`) and its prose: the lines outside every fence, inline code
/// spans removed, each ending in a newline.
fn scan(text: &str) -> Result<(Vec<Fence>, String), String> {
    let mut list = Vec::new();
    let mut prose = String::new();
    let mut open: Option<(char, usize, usize, Fence)> = None;
    let mut in_span = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if let Some((c, n, opener_indent, fence)) = open.as_mut() {
            let closing = trimmed.trim_end();
            if closing.len() >= *n && closing.chars().all(|x| x == *c) {
                list.push(open.take().unwrap().3);
                continue;
            } else {
                let strip = indent.min(*opener_indent);
                fence.body.push_str(&line[strip..]);
                fence.body.push('\n');
            }
        } else if let Some(c) = trimmed.chars().next().filter(|c| *c == '`' || *c == '~') {
            let run = trimmed.chars().take_while(|x| *x == c).count();
            // CommonMark: a backtick fence's info string holds no backtick, else it is a code span
            if run >= 3 && !(c == '`' && trimmed[run..].contains('`')) {
                if in_span {
                    return Err("a code span is never closed".to_string());
                }
                let tag = trimmed[run..].to_string();
                open = Some((c, run, indent, Fence { tag, body: String::new() }));
                continue;
            }
        }
        if open.is_none() {
            // the parts between backticks are code spans; a span may wrap, but not past a blank line
            if line.trim().is_empty() && in_span {
                return Err("a code span is never closed".to_string());
            }
            for (i, part) in line.split('`').enumerate() {
                if i > 0 {
                    in_span = !in_span;
                }
                if !in_span {
                    prose.push_str(part);
                }
            }
            prose.push('\n');
        }
    }
    match open {
        Some(_) => Err("a code fence is never closed".to_string()),
        None if in_span => Err("a code span is never closed".to_string()),
        None => Ok((list, prose)),
    }
}

/// The contents of the fences tagged exactly `toml`.
fn toml_blocks(text: &str) -> Result<Vec<String>, String> {
    Ok(fences(text)?.into_iter().filter(|f| f.tag == "toml").map(|f| f.body).collect())
}

/// The first line of a block must say the file it goes in: a comment ending in `/<kind>.toml`.
fn check_first_line(block: &str, kind: &str) -> Result<(), String> {
    let first = block.lines().next().unwrap_or("");
    if first.starts_with('#') && first.trim_end().ends_with(&format!("/{kind}.toml")) {
        Ok(())
    } else {
        Err(format!("first line {first:?} should be a comment ending in /{kind}.toml"))
    }
}

#[test]
fn every_toml_block_is_an_example_and_every_example_is_shown() {
    let files: Vec<(String, String)> =
        examples().into_iter().map(|(name, text)| (name, format!("{}\n", text.trim_end_matches('\n')))).collect();
    let mut shown = vec![false; files.len()];
    for (page, text) in pages() {
        for block in toml_blocks(&text).unwrap_or_else(|e| panic!("{page}: {e}")) {
            let first = block.lines().next().unwrap_or("");
            let Some(i) = files.iter().position(|(_, f)| *f == block) else {
                panic!("{page}: a toml block is no example file (first line: {first:?})");
            };
            shown[i] = true;
            if let Err(e) = check_first_line(&block, second_extension(&files[i].0)) {
                panic!("{page}: {}: {e}", files[i].0);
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
        for fence in fences(&text).unwrap_or_else(|e| panic!("{page}: {e}")) {
            let lower = fence.tag.trim().to_lowercase();
            assert!(
                !lower.starts_with("toml") || fence.tag == "toml",
                "{page}: fence tagged {:?} would escape the pairing; use exactly ```toml",
                fence.tag
            );
        }
    }
}

#[test]
fn toml_blocks_reads_only_toml_fences() {
    let t = "a\n```toml\nx = 1\n```\n```sh\ny\n```\n```toml\n[s]\nk = 2\n```\n";
    assert_eq!(toml_blocks(t).unwrap(), vec!["x = 1\n".to_string(), "[s]\nk = 2\n".to_string()]);
}

fn tags(text: &str) -> Vec<String> {
    fences(text).unwrap().into_iter().map(|f| f.tag).collect()
}

#[test]
fn fences_skip_the_inside_of_a_fence() {
    assert_eq!(tags("```sh\n```toml\n```\n```TOML\nx\n```\n"), vec!["sh", "TOML"]);
}

#[test]
fn an_indented_fence_is_read_and_its_indentation_removed() {
    let t = "- item\n\n  ```toml\n  # a\n    b = 1\n c = 2\n  ```\n";
    assert_eq!(toml_blocks(t).unwrap(), vec!["# a\n  b = 1\nc = 2\n".to_string()]);
}

#[test]
fn a_block_in_a_list_item_matches_its_example_byte_for_byte() {
    let t = "1. step\n   ```toml\n   # ~/.config/alpheus/bar.toml\n   height = 28\n   ```\n";
    assert_eq!(toml_blocks(t).unwrap(), vec!["# ~/.config/alpheus/bar.toml\nheight = 28\n".to_string()]);
}

#[test]
fn tilde_and_long_fences_are_read() {
    assert_eq!(tags("~~~TOML\nx\n~~~\n"), vec!["TOML"]);
    assert_eq!(tags("````toml  \nx\n````\n"), vec!["toml  "]);
    // a shorter run, or the other character, does not close
    assert_eq!(toml_blocks("````toml\n```\n~~~~\nx\n````\n").unwrap(), vec!["```\n~~~~\nx\n".to_string()]);
    assert_eq!(toml_blocks("~~~toml\nx\n```\n~~~\n").unwrap(), vec!["x\n```\n".to_string()]);
    // a closing line may be longer
    assert_eq!(toml_blocks("```toml\nx\n`````\n").unwrap(), vec!["x\n".to_string()]);
}

#[test]
fn an_unclosed_fence_is_an_error() {
    assert!(fences("a\n```toml\nx = 1\n").is_err());
    assert!(toml_blocks("~~~sh\nx\n```\n").is_err());
}

#[test]
fn the_first_line_names_the_kind_of_file() {
    assert!(check_first_line("# ~/.config/alpheus/bar.toml\nx\n", "bar").is_ok());
    assert!(check_first_line("# ~/.config/alpheus/bar.toml\nx\n", "launcher").is_err());
    assert!(check_first_line("height = 1\n", "bar").is_err());
    assert!(check_first_line("~/.config/alpheus/bar.toml\nx\n", "bar").is_err());
    assert!(check_first_line("", "bar").is_err());
}

#[test]
fn an_example_name_needs_a_recipe_part() {
    assert!(check_example_name("minimal-bar.bar.toml").is_ok());
    assert!(check_example_name(".bar.toml").is_err());
    assert!(check_example_name("..x.bar.toml").is_err());
    assert!(check_example_name("foo.toml").is_err());
    assert!(check_example_name("notes.md").is_err());
    assert!(check_example_name("x.displays.toml").is_err());
}

const REPO: &str = "https://github.com/mornepousse/alpheus/";

/// The target of every Markdown link `[text](target)` of `prose`, in order; a title after the
/// target (`[a](Theme "t")`) is cut off at the first whitespace.
fn link_targets(prose: &str) -> Vec<&str> {
    let mut targets = Vec::new();
    let mut rest = prose;
    while let Some(at) = rest.find("](") {
        rest = &rest[at + 2..];
        if let Some(end) = rest.find(')') {
            targets.push(rest[..end].split_whitespace().next().unwrap_or(""));
            rest = &rest[end..];
        }
    }
    targets
}

/// A form of link the check does not follow, so a page may not use it: a reference definition, an
/// autolink, a wiki link, or a bare URL (GitHub links it) outside `](…)`.
fn unchecked_form(prose: &str) -> Option<&'static str> {
    for line in prose.lines() {
        let line = line.trim_start();
        if line.starts_with('[') && line.find(']').is_some_and(|i| line[i + 1..].starts_with(':')) {
            return Some("a reference definition `[x]: …`");
        }
    }
    if prose.contains("<http") {
        return Some("an autolink `<http…>`");
    }
    if prose.contains("[[") {
        return Some("a wiki link `[[…]]`");
    }
    // what is left once every `](target)` is cut out must hold no URL
    let mut left = String::new();
    let mut rest = prose;
    while let Some(at) = rest.find("](") {
        left.push_str(&rest[..at]);
        rest = &rest[at + 2..];
        rest = rest.find(')').map_or("", |end| &rest[end + 1..]);
    }
    left.push_str(rest);
    if left.contains("http://") || left.contains("https://") {
        return Some("a bare URL outside `](…)`");
    }
    None
}

/// Whether one link target of a wiki page resolves. Anchors (`#…`) are not checked, on purpose:
/// GitHub derives them from headings and the wiki renders them its own way.
fn check_target(target: &str, repo: &Path, wiki: &Path) -> Result<(), String> {
    if target.starts_with('#') {
        return Ok(());
    }
    let path = target.split('#').next().unwrap();
    if let Some(file) = path.strip_prefix(&format!("{REPO}blob/main/")) {
        let ok = repo.join(file).is_file();
        ok.then_some(()).ok_or_else(|| format!("{target} names no file of the repository"))
    } else if let Some(dir) = path.strip_prefix(&format!("{REPO}tree/main/")) {
        let ok = repo.join(dir).is_dir();
        ok.then_some(()).ok_or_else(|| format!("{target} names no folder of the repository"))
    } else if path.starts_with("http://") || path.starts_with("https://") {
        Ok(())
    } else {
        let ok = wiki.join(format!("{path}.md")).is_file();
        ok.then_some(()).ok_or_else(|| format!("{target} names no wiki page"))
    }
}

#[test]
fn link_targets_reads_every_link() {
    assert_eq!(link_targets("[a](Theme) [b](https://x.org) [c](Home#top)"), vec!["Theme", "https://x.org", "Home#top"]);
    assert_eq!(link_targets("[a](Theme \"a title\") [b](Home 'x')"), vec!["Theme", "Home"]);
}

#[test]
fn prose_leaves_out_fences_and_code_spans() {
    let (_, prose) = scan("a `[[x]]` b\n```toml\n[[arr]]\n```\n[c](Home)\n").unwrap();
    assert_eq!(prose, "a  b\n[c](Home)\n");
}

#[test]
fn unchecked_forms_are_refused() {
    assert_eq!(unchecked_form("[a](Theme) and [b](https://x.org/y)\n"), None);
    assert!(unchecked_form("[x]: https://x.org\n").is_some());
    assert!(unchecked_form("  [x]: Home\n").is_some());
    assert!(unchecked_form("see <https://x.org>\n").is_some());
    assert!(unchecked_form("see [[Theme]]\n").is_some());
    assert!(unchecked_form("see https://x.org here\n").is_some());
    assert!(unchecked_form("see http://x.org here\n").is_some());
    assert!(unchecked_form("see [t](Home) then http://x.org\n").is_some());
}

#[test]
fn a_target_resolves_to_a_page_a_file_or_a_folder() {
    let wiki = wiki_dir();
    let repo = wiki.join("../..");
    let ok = |t: &str| check_target(t, &repo, &wiki).is_ok();
    assert!(ok("Getting-started"));
    assert!(ok("Getting-started#top"));
    assert!(ok("#local"));
    assert!(ok("https://example.org/x"));
    assert!(!ok("No-such-page"));
    assert!(ok(&format!("{REPO}blob/main/docs/configuration.md#where")));
    assert!(!ok(&format!("{REPO}blob/main/docs/nope.md")));
    assert!(!ok(&format!("{REPO}blob/main/docs/wiki")));
    assert!(ok(&format!("{REPO}tree/main/docs/wiki")));
    assert!(!ok(&format!("{REPO}tree/main/docs/nope")));
    assert!(!ok(&format!("{REPO}tree/main/docs/configuration.md")));
}

#[test]
fn wiki_links_resolve() {
    let repo = wiki_dir().join("../..");
    for (page, text) in pages() {
        let (_, prose) = scan(&text).unwrap_or_else(|e| panic!("{page}: {e}"));
        if let Some(form) = unchecked_form(&prose) {
            panic!("{page}: {form} is not checked; write [text](target)");
        }
        for target in link_targets(&prose) {
            if let Err(e) = check_target(target, &repo, &wiki_dir()) {
                panic!("{page}: {e}");
            }
        }
    }
}

#[test]
fn a_code_span_wrapped_over_two_lines_keeps_the_next_link() {
    let (_, prose) = scan("a `x\ny` [c](Home)\n\nb\n").unwrap();
    assert_eq!(link_targets(&prose), vec!["Home"]);
}

#[test]
fn an_unclosed_code_span_is_an_error() {
    for text in ["a `x\n\n[c](Home)\n", "a `x\n```sh\n```\n", "a `x [c](Home)\n"] {
        assert_eq!(scan(text).err().as_deref(), Some("a code span is never closed"), "{text:?}");
    }
}

#[test]
fn an_inline_span_at_the_start_of_a_line_is_not_a_fence() {
    let (fences, prose) = scan("```x``` [a](Home)\n").unwrap();
    assert!(fences.is_empty());
    assert_eq!(link_targets(&prose), vec!["Home"]);
}

#[test]
fn a_config_example_with_key_bindings_is_refused() {
    let err = unchecked_config("[keys.bindings]\nquit = \"q\"\n").unwrap();
    assert!(err.contains("keymap"), "{err}");
    assert!(unchecked_config("[ui]\n").is_none());
}
