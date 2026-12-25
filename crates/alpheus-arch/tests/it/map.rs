//! A tidied crate's `MAP.md` is true: the page a reader, human or model, opens before any source
//! lists every production file of the crate once, at its path, with the first sentence of the
//! file's own `//!` doc. Held for every crate of `MAPPED`, the tidied crates whose map is written. See
//! docs/STYLE.md ("A tidied crate").
//!
//! The map is the first fenced block of the page: a tree, two spaces per level, a name and then
//! its text. A name that ends in `/` is a folder, and the lines indented under it are in it. A
//! folder's line with a text stands for the folder's `mod.rs`; a folder's line without one lists
//! nothing, and its `mod.rs` then has a line of its own.

use std::path::Path;

use crate::source::{is_test_file, read, root, rust_files};
use crate::tidy::{rel, tidied};

/// The tidied crates that have their map. Every name here is also in `TIDY` (`crates/alpheus-arch/tests/it/tidy.rs`):
/// a crate is tidied first and mapped in a later pass. The table only grows.
const MAPPED: &[&str] = &[
    "alpheus-bar",
    "alpheus-card",
    "alpheus-quick",
    "alpheus-sources",
    "alpheus-compositor",
    "alpheus-config",
    "alpheus-displays",
    "alpheus-timer",
    "alpheus-notes",
    "alpheus-captures",
    "alpheus-shield",
    "alpheus-status",
    "alpheus-popups",
    "alpheus-settings",
    "alpheus-notify",
    "alpheus-sources-dbus",
    "alpheus-session-bus",
    "alpheus-launcher",
    "alpheus-paint",
    "alpheus-surface",
    "alpheus-base",
    "alpheus-center",
    "alpheus-launch",
    "alpheus-wifi-qr",
    "alpheus-pinentry",
    "alpheus-polkit-prompt",
    "alpheus-keyring-prompt",
    "alpheus-polkit",
    "alpheus-lock",
    "alpheus",
    "alpheus-common",
    "alpheus-vocab",
    "alpheus-daemon",
];

/// One file a map lists: its path under the crate's folder, the text beside it, the page's line.
#[derive(Debug, PartialEq)]
struct Listed {
    path: String,
    text: String,
    line: usize,
}

/// `text` with each run of whitespace as one space and no trailing period.
fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches('.').to_string()
}

/// The first sentence of a source's `//!` doc: its first paragraph (the `//!` lines from the top
/// of the file to the first empty `//!` or the doc's end) on one line, cut before the first period
/// that a space follows. So a period inside a path or a name ends nothing.
fn first_sentence(src: &str) -> String {
    let lines = src.lines().map_while(|line| line.strip_prefix("//!")).map(str::trim).take_while(|text| !text.is_empty());
    let paragraph = lines.collect::<Vec<_>>().join(" ");
    plain(paragraph.split_once(". ").map_or(paragraph.as_str(), |(sentence, _)| sentence))
}

/// The files the map of a page lists (the header says how the tree is read).
fn listed(page: &str) -> Vec<Listed> {
    let mut out = Vec::new();
    let mut folders: Vec<&str> = Vec::new();
    let block = page.lines().enumerate().skip_while(|(_, line)| !line.starts_with("```")).skip(1);
    for (index, line) in block.take_while(|(_, line)| !line.starts_with("```")) {
        let rest = line.trim_start();
        let Some(name) = rest.split_whitespace().next() else { continue };
        folders.truncate((line.len() - rest.len()) / 2);
        let text = plain(&rest[name.len()..]);
        let path = format!("{}{name}", folders.concat());
        if name.ends_with('/') {
            folders.push(name);
            if !text.is_empty() {
                out.push(Listed { path: format!("{path}mod.rs"), text, line: index + 1 });
            }
        } else {
            out.push(Listed { path, text, line: index + 1 });
        }
    }
    out
}

/// What is wrong between the files a page's map lists and the production `files` of its crate.
fn listing_faults(page: &str, listed: &[Listed], files: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for file in files {
        match listed.iter().filter(|l| &l.path == file).count() {
            0 => out.push(format!("add `{file}` to {page}, with the first sentence of its `//!`")),
            1 => {}
            n => out.push(format!("{page} lists `{file}` {n} times: a file has one line")),
        }
    }
    for l in listed.iter().filter(|l| !files.contains(&l.path)) {
        out.push(format!(
            "{page}:{}: `{}` is no production file of the crate: remove the line, or give it the file's present path",
            l.line, l.path
        ));
    }
    out
}

/// What is wrong between the text a page's map gives a file and the file's source.
fn text_fault(page: &str, listed: &Listed, src: &str) -> Option<String> {
    let said = first_sentence(src);
    if said.is_empty() {
        return Some(format!("`{}` has no `//!` doc: write its first sentence, then the same words on its line of {page}", listed.path));
    }
    (said != listed.text).then(|| {
        format!(
            "{page}:{}: the map's line for `{}` no longer matches its `//!`: the file says \"{said}\", the map \"{}\"; make them the same",
            listed.line, listed.path, listed.text
        )
    })
}

/// The production files of a crate as the map names them: `src/input/wheel.rs`.
fn production_files(src: &Path) -> Vec<String> {
    rust_files(src).iter().map(|f| rel(src, f)).filter(|f| !is_test_file(f)).map(|f| format!("src/{f}")).collect()
}

/// Each mapped crate as (its page's name, the page's text or None, its `src` folder).
fn pages() -> Vec<(String, Option<String>, std::path::PathBuf)> {
    let root = root();
    let page = |src: &Path| src.with_file_name("MAP.md");
    let mapped = tidied(&root).into_iter().filter(|(name, _)| MAPPED.contains(&name.as_str()));
    mapped.map(|(_, src)| (rel(&root, &page(&src)), std::fs::read_to_string(page(&src)).ok(), src)).collect()
}

#[test]
fn every_mapped_crate_is_tidied() {
    let tidy: Vec<String> = tidied(&root()).into_iter().map(|(name, _)| name).collect();
    let strays: Vec<&str> = MAPPED.iter().copied().filter(|name| !tidy.iter().any(|t| t == name)).collect();
    assert_eq!(strays, Vec::<&str>::new(), "a crate of MAPPED is first a crate of TIDY");
    assert_eq!(pages().len(), MAPPED.len(), "every crate of MAPPED has its page read");
}

#[test]
fn the_map_lists_every_file() {
    let (mut faults, mut seen) = (Vec::new(), 0);
    for (name, page, src) in pages() {
        let Some(page) = page else {
            faults.push(format!("{name} is missing: a tidied crate has a map of its files beside its `AGENTS.md`"));
            continue;
        };
        let files = production_files(&src);
        seen += files.len();
        faults.extend(listing_faults(&name, &listed(&page), &files));
    }
    assert!(seen >= 60, "the production files were read: {seen}");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_map_says_what_the_file_says() {
    let (mut faults, mut seen) = (Vec::new(), 0);
    for (name, page, src) in pages() {
        for l in listed(&page.unwrap_or_default()) {
            // A line that names no file is `the_map_lists_every_file`'s to report.
            let file = src.with_file_name(&l.path);
            if file.is_file() {
                seen += 1;
                faults.extend(text_fault(&name, &l, &read(&file)));
            }
        }
    }
    assert!(seen >= 60, "the listed files were read: {seen}");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_map_s_tree_reading_bites() {
    let page = "# x: map\n\nIntro `src/not/read.rs`.\n\n```\nsrc/\n  lib.rs        The  crate.\n  input/        What the pointer does.\n    wheel.rs    `Wheel`, the notches\n    actions/\n      mod.rs    `Action`, a click.\n      run.rs\n  launch/\n    run.rs      A command.\n```\n\nTests: `src/after/it.rs`.\n\n```\nsrc/\n  second.rs     Not the map.\n```\n";
    let got: Vec<(String, String, usize)> = listed(page).into_iter().map(|l| (l.path, l.text, l.line)).collect();
    let want = [
        ("src/lib.rs", "The crate", 7),
        ("src/input/mod.rs", "What the pointer does", 8),
        ("src/input/wheel.rs", "`Wheel`, the notches", 9),
        ("src/input/actions/mod.rs", "`Action`, a click", 11),
        ("src/input/actions/run.rs", "", 12),
        ("src/launch/run.rs", "A command", 14),
    ];
    assert_eq!(got, want.map(|(p, t, l)| (p.to_string(), t.to_string(), l)));
    assert!(listed("# x: map\n\nNo tree here.\n").is_empty());
}

#[test]
fn the_map_s_listing_bites() {
    let entry = |path: &str| Listed { path: path.to_string(), text: String::new(), line: 7 };
    let files = ["src/lib.rs".to_string(), "src/input/wheel.rs".to_string()];
    assert!(listing_faults("crates/x/MAP.md", &[entry("src/lib.rs"), entry("src/input/wheel.rs")], &files).is_empty());
    assert_eq!(
        listing_faults("crates/x/MAP.md", &[entry("src/lib.rs")], &files),
        ["add `src/input/wheel.rs` to crates/x/MAP.md, with the first sentence of its `//!`"],
        "a file the map forgot"
    );
    let twice = listing_faults("crates/x/MAP.md", &[entry("src/lib.rs"), entry("src/lib.rs"), entry("src/input/wheel.rs")], &files);
    assert_eq!(twice, ["crates/x/MAP.md lists `src/lib.rs` 2 times: a file has one line"]);
    let gone = listing_faults("crates/x/MAP.md", &[entry("src/lib.rs"), entry("src/input/wheel.rs"), entry("src/input/gone.rs")], &files);
    assert_eq!(gone.len(), 1, "a file that is gone, or a test file");
    assert!(gone[0].starts_with("crates/x/MAP.md:7: `src/input/gone.rs` is no production file"), "{gone:?}");
}

#[test]
fn the_map_s_text_reading_bites() {
    assert_eq!(
        first_sentence("//! `Wheel`, scroll notches\n//! added up.   Pure: no timer.\n//!\n//! More.\nfn f() {}\n"),
        "`Wheel`, scroll notches added up"
    );
    assert_eq!(
        first_sentence("//! The table of docs/STYLE.md and `a.b`, in v0.4.\n//!\n//! More. And more.\n"),
        "The table of docs/STYLE.md and `a.b`, in v0.4"
    );
    assert_eq!(first_sentence("//! One line, no period\nuse a::b;\n"), "One line, no period");
    assert_eq!(first_sentence("// A comment.\n//! Too late.\n"), "", "the doc opens the file");
    assert_eq!(first_sentence("use a::b;\n"), "");

    let entry = |text: &str| Listed { path: "src/input/wheel.rs".to_string(), text: plain(text), line: 9 };
    let src = "//! `Wheel`, scroll notches added up. Pure.\n";
    assert_eq!(
        text_fault("crates/x/MAP.md", &entry("`Wheel`,  scroll notches added up."), src),
        None,
        "spaces and the period are not read"
    );
    let stale = text_fault("crates/x/MAP.md", &entry("`Wheel`, scroll events."), src).expect("a line the file no longer says");
    assert!(stale.starts_with("crates/x/MAP.md:9: the map's line for `src/input/wheel.rs` no longer matches its `//!`"), "{stale}");
    assert!(text_fault("crates/x/MAP.md", &entry(""), src).is_some(), "a line without its text");
    let silent = text_fault("crates/x/MAP.md", &entry("`Wheel`."), "use a::b;\n").expect("a file without a doc");
    assert!(silent.starts_with("`src/input/wheel.rs` has no `//!` doc"), "{silent}");
}
