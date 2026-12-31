//! Hyprland's config lines read as binds, variables, sources, submaps and groups.
//!
//! `bind* = MODS, key, dispatcher[, args]` (and `bindd*` with an inline description) become binds,
//! `$name = value` defines a variable, `source = …` names the next file(s) (with globs in the last
//! component), `submap = name` opens a group until `submap = reset`, `# ── Name ──` opens a group;
//! mouse binds (`bindm*` or `mouse:*` keys) and lines inside `{ … }` blocks are skipped.

use crate::tools::binds::describe::{self, rule_name};
use crate::tools::binds::dialect::Dialect;
use crate::tools::binds::files::Files;
use crate::tools::binds::mango::split_comment;
use crate::tools::binds::parse::Parse;
use crate::tools::binds::sway::include;
use std::path::{Path, PathBuf};

/// Parses one file's `text` (its folder is `here`) into `st`; gives the `source =` paths, in order.
pub(crate) fn parse(text: &str, here: &Path, st: &mut Parse, files: &dyn Files, taken: &[PathBuf]) -> Vec<PathBuf> {
    let mut sources = Vec::new();
    let mut block_depth: usize = 0;
    let mut before_submap: Option<String> = None;
    for raw in text.lines() {
        let line = st.cut_line(raw).trim();
        if line.is_empty() {
            st.above = None;
            continue;
        }
        if let Some(comment) = line.strip_prefix('#') {
            let comment = comment.trim_start_matches('#').trim();
            match rule_name(comment) {
                Some(Some(name)) if block_depth == 0 && before_submap.is_none() => {
                    st.open_group(name.to_string());
                    st.above = None;
                }
                Some(_) => st.above = None,
                None if block_depth == 0 => st.above = Some(comment.to_string()).filter(|c| !c.is_empty()),
                None => {}
            }
            continue;
        }
        let above = st.above.take();
        let (code, trailing) = split_comment(line);
        if block_depth > 0 {
            update_depth(code, &mut block_depth);
            continue;
        }
        if code.ends_with('{') || code.starts_with('}') {
            update_depth(code, &mut block_depth);
            continue;
        }
        let Some((key, value)) = code.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if let Some(name) = key.strip_prefix('$') {
            let name = name.trim();
            if !name.is_empty() {
                let expanded = st.expand(value);
                st.define(name, &expanded);
            }
            continue;
        }
        match key {
            "source" if !value.is_empty() => {
                let expanded = st.expand(value);
                include(&expanded, here, files, st, &mut sources, taken);
            }
            "submap" => {
                let name = st.expand(value);
                let name = name.trim();
                if name.is_empty() || name.eq_ignore_ascii_case("reset") {
                    if let Some(prev) = before_submap.take() {
                        st.open_group(prev);
                    }
                } else {
                    let prev = st.enter_group(name.to_string());
                    if before_submap.is_none() {
                        before_submap = Some(prev);
                    }
                }
            }
            k if is_bind(k) && !is_mouse_bind(k) => {
                bind(value, has_description(k), trailing, above, st);
            }
            _ => {}
        }
    }
    if let Some(prev) = before_submap {
        st.open_group(prev);
    }
    sources
}

/// Counts `{` and `}` on a Hyprland config line outside comments.
fn update_depth(code: &str, depth: &mut usize) {
    for c in code.chars() {
        match c {
            '{' => *depth = depth.saturating_add(1),
            '}' => *depth = depth.saturating_sub(1),
            _ => {}
        }
    }
}

/// `bind` followed by Hyprland's flag letters (`l r c g o e n m t i s d p u`).
fn is_bind(key: &str) -> bool {
    key.strip_prefix("bind").is_some_and(|flags| {
        flags.chars().all(|c| matches!(c, 'l' | 'r' | 'c' | 'g' | 'o' | 'e' | 'n' | 'm' | 't' | 'i' | 's' | 'd' | 'p' | 'u'))
    })
}

fn is_mouse_bind(key: &str) -> bool {
    key.strip_prefix("bind").is_some_and(|flags| flags.contains('m'))
}

fn has_description(key: &str) -> bool {
    key.strip_prefix("bind").is_some_and(|flags| flags.contains('d'))
}

/// Whether a Hyprland key name is a mouse button or scroll wheel.
fn is_mouse_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.starts_with("mouse:") || matches!(lower.as_str(), "mouse_down" | "mouse_up" | "mouse_left" | "mouse_right")
}

/// One Hyprland bind: `MODS, key, [description, ]dispatcher[, params]`.
fn bind(value: &str, described: bool, trailing: Option<&str>, above: Option<String>, st: &mut Parse) {
    let (mods_raw, key_raw, inline_desc, dispatcher_raw, params_raw) = if described {
        let mut parts = value.splitn(5, ',').map(str::trim);
        let mods = parts.next().unwrap_or_default();
        let key = parts.next().unwrap_or_default();
        let desc = parts.next().unwrap_or_default();
        let disp = parts.next().unwrap_or_default();
        let params = parts.next().unwrap_or_default();
        (mods, key, Some(desc).filter(|d| !d.is_empty()), disp, params)
    } else {
        let mut parts = value.splitn(4, ',').map(str::trim);
        let mods = parts.next().unwrap_or_default();
        let key = parts.next().unwrap_or_default();
        let disp = parts.next().unwrap_or_default();
        let params = parts.next().unwrap_or_default();
        (mods, key, None, disp, params)
    };
    let key = st.expand(key_raw);
    let key = key.trim();
    if is_mouse_key(key) {
        return;
    }
    let dispatcher = st.expand(dispatcher_raw);
    let dispatcher = dispatcher.trim();
    if key.is_empty() || dispatcher.is_empty() {
        st.out.not_understood += 1;
        return;
    }
    let mods = st.expand(mods_raw);
    let params = st.expand(params_raw);
    let params = params.trim();
    let description = match (inline_desc, trailing, above) {
        (Some(d), _, _) => st.expand(d),
        (None, Some(t), _) => t.to_string(),
        (None, None, Some(a)) => a,
        (None, None, None) => describe::humanise(Dialect::Hyprland, dispatcher, params),
    };
    let command = if params.is_empty() { dispatcher.to_string() } else { format!("{dispatcher}, {params}") };
    st.push(describe::combo(Dialect::Hyprland, &mods, key), description, command);
}
