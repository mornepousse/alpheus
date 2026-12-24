//! Re-exports across crates, counted per crate. A `pub use` (any reach) of another workspace
//! crate's item gives that item a second path, and a caller that takes it hides an edge of the
//! graph from whoever reads the call site. Counted: the `pub use` and `pub(...) use` statements of
//! a crate's `src/`, production code only, whose tree names another workspace crate: written in
//! full (`pub use alpheus_base::log;`, `pub use ::alpheus_base::log as l;`), in a group, or through
//! a name a private `use` of the same file bound (`use alpheus_timer::focus::timer as t;` then
//! `pub use t::Timer;`). One statement counts once, however many items it names. The rows only fall;
//! a crate without a row re-exports nothing. The daemon's own counter
//! (`crates/alpheus-daemon/tests/ratchets/reexports.rs`) says why its two stay.

use crate::source::{members, production, read, root, rust_files};

/// The statements each crate keeps, and why: (crate, statements, reason). Only falls.
const KEPT: &[(&str, usize, &str)] = &[
    ("alpheus", 1, "the program's library is the control center's: `alpheus_center::*`, for its integration tests"),
    (
        "alpheus-bar",
        7,
        "the bar's painter and list offer the cell, shape and pixel words of surface and paint beside their own; `run` offers the scope",
    ),
    ("alpheus-base", 4, "the daemon's base gives the clock, text and state-file words of common under the paths the daemon always used"),
    ("alpheus-card", 2, "the three prompts take the font's config and the wipe of a secret from the card they draw"),
    ("alpheus-center", 2, "the control center's library is how its program and tests reach common's backends, config and paths"),
    ("alpheus-config", 3, "a config struct that common's parsers own is offered beside the structs of the section that holds it"),
    (
        "alpheus-daemon",
        2,
        "`App` holds the object of a feature that is only its leaf (`config_errors`, `failed`): see the daemon's counter",
    ),
    ("alpheus-launch", 1, "the client parses a clock with common's parser and its tests name it there"),
    ("alpheus-lock", 2, "the lock offers the hardening and the wipe it applies, the same words as the prompts"),
    ("alpheus-notify", 3, "the notification model is written in the vocabulary's types and the sources' clamps: its callers build them"),
    ("alpheus-polkit-prompt", 1, "the prompt's app names the card's font config where its style is read"),
    ("alpheus-quick", 3, "the panel's model is written in the session's actions and the vocabulary's focus and shield views"),
    ("alpheus-session-bus", 1, "the MPRIS reader fills the players model of sources and offers it with its reader"),
    ("alpheus-shield", 2, "the shield's rows are the vocabulary's (`NightRow`, `UsbDevice`), offered where they are filled"),
    ("alpheus-sources-dbus", 1, "the uplink reader fills the model of sources and offers it with its reader"),
    ("alpheus-surface", 1, "the grid measures text with the base's width and offers the two functions to what lays cells out"),
];

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// A leaf of a `use` tree: its segments, and the name it binds.
type Leaf = (Vec<String>, String);

/// The leaves of one `use` tree (`a::{b, c as d}`), as (segments, the name it binds); the index
/// after the tree. A glob binds `*`, a `self` leaf its parent's name.
fn leaves(b: &[u8], mut i: usize, prefix: &[String], out: &mut Vec<Leaf>) -> usize {
    let skip = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        i
    };
    i = skip(i);
    if b.get(i) == Some(&b'{') {
        i += 1;
        loop {
            i = skip(i);
            match b.get(i) {
                None => return i,
                Some(b'}') => return i + 1,
                Some(b',') => i += 1,
                Some(_) => {
                    let next = leaves(b, i, prefix, out);
                    if next == i {
                        return i;
                    }
                    i = next;
                }
            }
        }
    }
    let start = i;
    while i < b.len() && (is_ident(b[i]) || b[i] == b'*') {
        i += 1;
    }
    if i == start {
        return i;
    }
    let mut path = prefix.to_vec();
    let segment = String::from_utf8_lossy(&b[start..i]).into_owned();
    if segment != "self" || path.is_empty() {
        path.push(segment);
    }
    let after = skip(i);
    if b[after..].starts_with(b"::") {
        return leaves(b, after + 2, &path, out);
    }
    let mut name = path[path.len() - 1].clone();
    if b[after..].starts_with(b"as") && b.get(after + 2).is_some_and(u8::is_ascii_whitespace) {
        let from = skip(after + 2);
        i = from + b[from..].iter().take_while(|c| is_ident(**c)).count();
        name = String::from_utf8_lossy(&b[from..i]).into_owned();
    }
    out.push((path, name));
    i
}

/// Every `use` statement of `code` (comments and test items already blanked): whether it is public
/// at any reach, and its leaves.
fn uses(code: &str) -> Vec<(bool, Vec<Leaf>)> {
    let b = code.as_bytes();
    let mut out = Vec::new();
    for (at, _) in code.match_indices("use ") {
        let line = code[code[..at].rfind('\n').map_or(0, |n| n + 1)..at].trim();
        let public = line == "pub" || line.starts_with("pub(") && line.ends_with(')');
        if !(line.is_empty() || public) {
            continue;
        }
        let mut from = at + "use ".len();
        while b.get(from).is_some_and(|c| c.is_ascii_whitespace() || *c == b':') {
            from += 1;
        }
        let mut found = Vec::new();
        leaves(b, from, &[], &mut found);
        out.push((public, found));
    }
    out
}

/// The re-exporting statements of one file of the crate `own`: `crates` are the workspace's, as
/// paths name them (`alpheus_base`).
fn reexports(src: &str, own: &str, crates: &[String]) -> usize {
    let code = production(src).code;
    let all = uses(&code);
    // A module of the file owns its name: `mod launch;` beside a function `launch` a `use` brought in.
    let own_mod = |name: &str| {
        code.lines().any(|l| {
            l.trim_start().trim_start_matches("pub ").strip_prefix("mod ").is_some_and(|m| m.trim_end_matches([';', ' ', '{']) == name)
        })
    };
    let other = |head: &str| head != own && crates.iter().any(|c| c == head);
    let mut bound: Vec<String> = Vec::new();
    for (_, found) in &all {
        for (path, name) in found {
            if (other(&path[0]) || bound.contains(&path[0])) && name != "*" && !bound.contains(name) && !own_mod(name) {
                bound.push(name.clone());
            }
        }
    }
    all.iter().filter(|(public, found)| *public && found.iter().any(|(path, _)| other(&path[0]) || bound.contains(&path[0]))).count()
}

/// Each crate's count, the crates at zero left out.
fn counts() -> Vec<(String, usize)> {
    let root = root();
    let all = members(&root);
    let crates: Vec<String> = all.iter().map(|(name, _)| name.replace('-', "_")).collect();
    let mut out = Vec::new();
    for (name, dir) in &all {
        let files = rust_files(&dir.join("src"));
        let found: usize = files.iter().map(|f| reexports(&read(f), &name.replace('-', "_"), &crates)).sum();
        if found > 0 {
            out.push((name.clone(), found));
        }
    }
    assert!(all.len() > 25, "the workspace's crates were not read: {}", all.len());
    out
}

#[test]
fn no_crate_re_exports_more_of_another() {
    let found = counts();
    let mut faults = Vec::new();
    for (name, n) in &found {
        match KEPT.iter().find(|(k, ..)| k == name) {
            None => faults.push(format!("{name}: {n} re-exports of another crate and no row: name the owning crate at the call site")),
            Some((_, kept, _)) if n > kept => {
                faults.push(format!("{name}: {n} found, over {kept}: name the owning crate at the call site"));
            }
            Some((_, kept, _)) if n < kept => faults.push(format!("{name}: {n} found, under {kept}: lower the row to {n}")),
            Some(_) => {}
        }
    }
    for (name, _, reason) in KEPT {
        if !found.iter().any(|(n, _)| n == name) {
            faults.push(format!("{name}: its row is stale, no re-export is left: remove it"));
        }
        assert!(reason.len() >= 20, "{name}: a kept row says why in a line");
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_re_export_of_another_crate_is_seen_in_every_spelling() {
    let crates: Vec<String> = ["alpheus_base", "alpheus_timer", "alpheus_bar"].map(String::from).to_vec();
    let n = |src: &str| reexports(src, "alpheus_bar", &crates);
    assert_eq!(n("pub use alpheus_base::log;\n"), 1);
    assert_eq!(n("pub(crate) use ::alpheus_base::log as l;\n"), 1, "a scope, a leading `::`, an alias");
    assert_eq!(n("    pub(in crate::x) use alpheus_timer::model::{\n        Timer, steps,\n    };\n"), 1, "one statement, once");
    assert_eq!(n("pub use {std::fmt, alpheus_base::log};\n"), 1, "inside a group");
    assert_eq!(n("use alpheus_timer::model as M;\npub use M::Timer;\n"), 1, "through a name a private use bound");
    assert_eq!(n("use alpheus_timer::{model, model::steps};\npub use steps::step;\npub use model::Timer;\n"), 2, "names bound in a group");
    assert_eq!(n("use alpheus_base::log;\nuse alpheus_timer::model::Timer;\npub use app::BarApp;\npub use std::fmt;\n"), 0);
    assert_eq!(
        n("pub use alpheus_bar::run;\npub use crate::run::Run;\npub use alpheus_other::x;\n"),
        0,
        "itself, no crate of the workspace"
    );
    assert_eq!(n("use alpheus_base::run::{launch, spawn};\nmod launch;\npub use launch::Launch;\n"), 0, "the file's own module");
    assert_eq!(n("// pub use alpheus_base::log;\n#[cfg(test)]\npub use alpheus_base::testing;\n"), 0, "a comment, a test item");
}
