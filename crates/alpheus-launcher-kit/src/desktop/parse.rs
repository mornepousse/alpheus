//! `parse`, the reading of one desktop file: its groups, escapes, lists, localized keys and visibility keys.

use super::bad_exec::BadExec;
use super::desktop_action::DesktopAction;
use super::desktop_entry::DesktopEntry;
use super::exec_context::{ExecContext, exec_argv};
use super::locale::Locale;
use super::parse_env::ParseEnv;
use super::verdict::Verdict;
use std::collections::HashMap;
use std::path::Path;

/// A real app uses well under ten of either: a hostile or malformed file declaring thousands
/// of keywords or actions must not bloat the catalog kept in memory.
const KEYWORDS_MAX: usize = 32;
const ACTIONS_MAX: usize = 16;

/// A group's keys, first occurrence wins; raw values (not yet unescaped).
pub(super) type Group<'t> = HashMap<&'t str, &'t str>;

/// The `[Desktop Entry]` group (which must come first) and the `[Desktop
/// Action x]` groups; any other group is ignored, as is a repeated one.
fn groups(text: &str) -> Result<(Group<'_>, HashMap<&str, Group<'_>>), String> {
    enum In<'t> {
        Main,
        Action(&'t str),
        Ignored,
    }
    // Some editors and the Windows notepad.exe write a leading byte-order mark; strip it once,
    // at the very start of the file, so it does not break the first group header's "[...]".
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut main: Option<Group> = None;
    let mut actions: HashMap<&str, Group> = HashMap::new();
    let mut current = In::Ignored;
    for (n, raw) in text.split('\n').enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            let name =
                line.strip_prefix('[').and_then(|l| l.strip_suffix(']')).ok_or_else(|| format!("line {}: bad group header", n + 1))?;
            current = if main.is_none() {
                if name != "Desktop Entry" {
                    return Err(format!("first group is [{name}], not [Desktop Entry]"));
                }
                main = Some(Group::new());
                In::Main
            } else {
                match name.strip_prefix("Desktop Action ") {
                    Some(key) if !actions.contains_key(key) => {
                        actions.insert(key, Group::new());
                        In::Action(key)
                    }
                    _ => In::Ignored,
                }
            };
            continue;
        }
        let (key, value) = line.split_once('=').ok_or_else(|| format!("line {}: not a key=value line", n + 1))?;
        let (key, value) = (key.trim_end(), value.trim_start());
        if key.is_empty() {
            return Err(format!("line {}: empty key", n + 1));
        }
        let group = match (&current, main.as_mut()) {
            (_, None) => return Err(format!("line {}: key before the [Desktop Entry] group", n + 1)),
            (In::Main, Some(m)) => m,
            // Inserted with its header; a key of a group that is not there is skipped like an ignored one.
            (In::Action(k), Some(_)) => match actions.get_mut(k) {
                Some(group) => group,
                None => continue,
            },
            (In::Ignored, Some(_)) => continue,
        };
        group.entry(key).or_insert(value);
    }
    main.map(|m| (m, actions)).ok_or_else(|| "no [Desktop Entry] group".to_string())
}

/// `\s \n \t \r \\` in any string; `\;` too in a list item. Unknown escapes are kept as written.
pub(super) fn escaped(c: char, in_list: bool) -> Option<char> {
    match c {
        's' => Some(' '),
        'n' => Some('\n'),
        't' => Some('\t'),
        'r' => Some('\r'),
        '\\' => Some('\\'),
        ';' if in_list => Some(';'),
        _ => None,
    }
}

fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some(e) => {
                if let Some(x) = escaped(e, false) {
                    out.push(x);
                } else {
                    out.push('\\');
                    out.push(e);
                }
            }
            None => out.push('\\'),
        }
    }
    out
}

/// A `;`-separated list (`\;` is a literal semicolon); empty items dropped.
fn list(raw: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut item = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        match c {
            ';' => items.push(std::mem::take(&mut item)),
            '\\' => match chars.next() {
                Some(e) => {
                    if let Some(x) = escaped(e, true) {
                        item.push(x);
                    } else {
                        item.push('\\');
                        item.push(e);
                    }
                }
                None => item.push('\\'),
            },
            c => item.push(c),
        }
    }
    items.push(item);
    items.retain(|i| !i.is_empty());
    items
}

/// A blank value (after trimming) is skipped in favour of the next candidate key: a present
/// but empty `Name[fr]=` must not make an otherwise valid entry disappear ("missing Name").
fn localized<'t>(g: &Group<'t>, locale: Option<&Locale>, key: &str) -> Option<&'t str> {
    let non_blank = |v: &&str| !v.trim().is_empty();
    match locale {
        Some(l) => l.keys(key).iter().find_map(|k| g.get(k.as_str()).copied().filter(non_blank)),
        None => g.get(key).copied().filter(non_blank),
    }
}

/// A non-blank string value, unescaped.
fn string(g: &Group, key: &str) -> Option<String> {
    g.get(key).map(|v| unescape(v)).filter(|v| !v.trim().is_empty())
}

pub(super) fn is_true(g: &Group, key: &str) -> bool {
    matches!(g.get(key).copied(), Some("true" | "1"))
}

fn listed(names: &[String], desktops: &[String]) -> bool {
    names.iter().any(|n| desktops.iter().any(|d| d.eq_ignore_ascii_case(n)))
}

/// Err(reason) for an invalid file (no [Desktop Entry] group first, missing Type/Name,
/// missing or invalid Exec for an application, file not UTF-8): treated as absent by the scan.
/// `Hidden=true` and `NoDisplay=true` mask before any other check: the usual minimal user
/// override ("[Desktop Entry]" + one of them) hides the system entry instead of counting as
/// a broken file.
pub fn parse(id: &str, path: &Path, text: &str, env: &ParseEnv) -> Result<Verdict, String> {
    let (main, action_groups) = groups(text)?;
    if is_true(&main, "Hidden") {
        return Ok(Verdict::Mask("Hidden"));
    }
    if is_true(&main, "NoDisplay") {
        return Ok(Verdict::Mask("NoDisplay"));
    }
    match main.get("Type").copied() {
        None => return Err("missing Type".into()),
        Some("Application") => {}
        Some(_) => return Ok(Verdict::Mask("not an application")),
    }
    let name =
        localized(&main, env.locale, "Name").map(unescape).filter(|n| !n.trim().is_empty()).ok_or_else(|| "missing Name".to_string())?;
    let exec = string(&main, "Exec").ok_or_else(|| "missing Exec".to_string())?;
    let icon = string(&main, "Icon");
    let ctx = ExecContext { name: &name, icon: icon.as_deref(), path };
    let argv = exec_argv(&exec, &ctx).map_err(|BadExec(m)| format!("invalid Exec: {m}"))?;
    if !env.desktops.is_empty() {
        if main.get("OnlyShowIn").is_some_and(|only| !listed(&list(only), env.desktops)) {
            return Ok(Verdict::Mask("OnlyShowIn"));
        }
        if main.get("NotShowIn").is_some_and(|not| listed(&list(not), env.desktops)) {
            return Ok(Verdict::Mask("NotShowIn"));
        }
    }
    if string(&main, "TryExec").is_some_and(|program| !(env.has_program)(&program)) {
        return Ok(Verdict::Mask("TryExec"));
    }
    // An app removed without its .desktop file (a store path collected by the GC, an /opt
    // directory deleted) leaves an Exec program that no longer exists: as if the file were
    // absent, so a valid entry of the same id in a lower directory still shows.
    if argv.first().is_some_and(|program| !(env.has_program)(program)) {
        return Err("program not found".into());
    }
    let mut actions: Vec<DesktopAction> = Vec::new();
    for key in main.get("Actions").map(|a| list(a)).unwrap_or_default() {
        if actions.len() >= ACTIONS_MAX {
            break;
        }
        if actions.iter().any(|a| a.key == key) {
            continue;
        }
        let Some(group) = action_groups.get(key.as_str()) else { continue };
        let Some(action_name) = localized(group, env.locale, "Name").map(unescape).filter(|n| !n.trim().is_empty()) else { continue };
        let Some(action_exec) = string(group, "Exec") else { continue };
        if exec_argv(&action_exec, &ctx).is_err() {
            continue;
        }
        actions.push(DesktopAction { key, name: action_name, exec: action_exec });
    }
    Ok(Verdict::Show(DesktopEntry {
        id: id.to_string(),
        path: path.to_path_buf(),
        generic_name: localized(&main, env.locale, "GenericName").map(unescape).filter(|s| !s.trim().is_empty()),
        comment: localized(&main, env.locale, "Comment").map(unescape).filter(|s| !s.trim().is_empty()),
        keywords: {
            let mut k = localized(&main, env.locale, "Keywords").map(list).unwrap_or_default();
            k.truncate(KEYWORDS_MAX);
            k
        },
        terminal: is_true(&main, "Terminal"),
        startup_wm_class: string(&main, "StartupWMClass"),
        name,
        icon,
        exec,
        actions,
    }))
}
