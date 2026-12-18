//! The bodies of the control center's settings replies, between the daemon and the center:
//! the listing (`settings`) and the apps of the notification history (`settings apps`). Text,
//! line by line, std only. A value is one line of TOML (`quote` and `list` print it), so a tab or a
//! line break in a name is escaped inside it and can never add a field or a line.
//!
//! Never:
//! - write a raw tab, line break or control character in a field: the encoder refuses it and the
//!   decoder never produces it, so a user's text cannot end a field or start a line;
//! - accept a key the table does not list, a key twice, or a body past its caps.
//!
//! See: docs/features/settings.md, docs/cli.md (the verbs), docs/features/control-center.md (Settings).

use super::{MAX_LINE, yes_no};
use crate::launcher_ipc::MAX_SETTINGS_BODY;
use crate::settings::keys::{self, Key};

/// The most apps `settings apps` lists.
pub const MAX_APPS: usize = 32;

/// Where a row's value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Set from the control center.
    Saved,
    /// The user's own file (`bar.toml`, `launcher.toml`, `theme.toml`).
    File,
    Default,
    /// Saved, but not applied: it no longer passes the checks.
    Stale,
}

impl Origin {
    fn word(self) -> &'static str {
        match self {
            Origin::Saved => "saved",
            Origin::File => "file",
            Origin::Default => "default",
            Origin::Stale => "stale",
        }
    }

    fn parse(s: &str) -> Option<Origin> {
        [Origin::Saved, Origin::File, Origin::Default, Origin::Stale].into_iter().find(|o| o.word() == s)
    }
}

/// One settable key as the daemon holds it. Values are one-line TOML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub key: &'static Key,
    pub origin: Origin,
    /// The value in effect (for a stale row, the saved one).
    pub value: String,
    /// What the user's file says, when it differs from `value` (the masked file value).
    pub file_value: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsBody {
    pub rows: Vec<Row>,
    /// A `[shield]` is configured (the trusted Wi-Fi row is shown only then).
    pub shield: bool,
    /// `[voice] stt` is set (the dictation row is live only then).
    pub stt: bool,
}

/// A field of a line: no control character at all.
fn clean(field: &str, what: &str) -> Result<(), String> {
    if field.chars().any(char::is_control) {
        return Err(format!("{what} has a control character"));
    }
    Ok(())
}

pub fn encode(b: &SettingsBody) -> Result<String, String> {
    let yes = |v: bool| if v { "yes" } else { "no" };
    let mut out = format!("shield {}\nstt {}\n", yes(b.shield), yes(b.stt));
    let mut seen: Vec<&str> = Vec::with_capacity(b.rows.len());
    for r in &b.rows {
        if seen.contains(&r.key.path) {
            return Err(format!("{} twice", r.key.path));
        }
        seen.push(r.key.path);
        if r.value.is_empty() || r.file_value.as_deref() == Some("") {
            return Err(format!("{}: an empty value", r.key.path));
        }
        for (field, what) in [(Some(&r.value), "value"), (r.file_value.as_ref(), "file value"), (r.note.as_ref(), "note")] {
            if let Some(f) = field {
                clean(f, what)?;
            }
        }
        let line = match (&r.file_value, &r.note) {
            (None, None) => format!("{}\t{}\t{}", r.key.path, r.origin.word(), r.value),
            (Some(f), None) => format!("{}\t{}\t{}\t{f}", r.key.path, r.origin.word(), r.value),
            (f, Some(n)) => format!("{}\t{}\t{}\t{}\t{n}", r.key.path, r.origin.word(), r.value, f.as_deref().unwrap_or("")),
        };
        if line.len() > MAX_LINE {
            return Err(format!("{}: line too long", r.key.path));
        }
        out.push_str(&line);
        out.push('\n');
    }
    if out.len() > MAX_SETTINGS_BODY {
        return Err("body too large".into());
    }
    Ok(out)
}

/// `body`'s lines, each non-empty and within `MAX_LINE`; the body within its cap.
fn lines(body: &str) -> Result<impl Iterator<Item = Result<&str, String>>, String> {
    if body.len() > MAX_SETTINGS_BODY {
        return Err("body too large".into());
    }
    Ok(body.strip_suffix('\n').unwrap_or(body).split('\n').filter(move |_| !body.is_empty()).map(|l| {
        if l.is_empty() {
            Err("empty line".to_string())
        } else if l.len() > MAX_LINE {
            Err("line too long".to_string())
        } else {
            Ok(l)
        }
    }))
}

pub fn decode(body: &str) -> Result<SettingsBody, String> {
    let mut lines = lines(body)?;
    let mut flag = |name: &str| -> Result<bool, String> {
        let line = lines.next().ok_or_else(|| format!("{name} is missing"))??;
        yes_no(line.strip_prefix(name).and_then(|r| r.strip_prefix(' ')).ok_or_else(|| format!("{name} is missing"))?)
    };
    let (shield, stt) = (flag("shield")?, flag("stt")?);
    let mut rows: Vec<Row> = Vec::new();
    for line in lines {
        let row = decode_row(line?)?;
        if rows.iter().any(|r| std::ptr::eq(r.key, row.key)) {
            return Err(format!("{} twice", row.key.path));
        }
        rows.push(row);
    }
    Ok(SettingsBody { rows, shield, stt })
}

fn decode_row(line: &str) -> Result<Row, String> {
    let mut f = line.split('\t');
    let (path, origin, value) = (f.next(), f.next(), f.next());
    let (file_value, note) = (f.next(), f.next());
    if f.next().is_some() {
        return Err("too many fields".into());
    }
    let (Some(path), Some(origin), Some(value)) = (path, origin, value) else { return Err("a line is cut short".into()) };
    let key = keys::key(path).ok_or("unknown key")?;
    let origin = Origin::parse(origin).ok_or("unknown origin")?;
    let some = |s: &str| (!s.is_empty()).then(|| s.to_string());
    if value.is_empty() {
        return Err(format!("{path}: an empty value"));
    }
    Ok(Row { key, origin, value: value.to_string(), file_value: file_value.and_then(some), note: note.and_then(some) })
}

/// One app name per line, each once, at most `MAX_APPS`.
pub fn encode_apps(apps: &[String]) -> Result<String, String> {
    check_apps(apps.iter().map(String::as_str))?;
    Ok(apps.iter().map(|a| format!("{a}\n")).collect())
}

pub fn decode_apps(body: &str) -> Result<Vec<String>, String> {
    let apps = lines(body)?.collect::<Result<Vec<_>, _>>()?;
    check_apps(apps.iter().copied())?;
    Ok(apps.into_iter().map(String::from).collect())
}

fn check_apps<'a>(apps: impl Iterator<Item = &'a str> + Clone) -> Result<(), String> {
    if apps.clone().count() > MAX_APPS {
        return Err("too many apps".into());
    }
    for (i, a) in apps.clone().enumerate() {
        if a.is_empty() || a.len() > MAX_LINE {
            return Err("an app name is empty or too long".into());
        }
        clean(a, "an app name")?;
        if apps.clone().take(i).any(|b| b == a) {
            return Err("an app twice".into());
        }
    }
    Ok(())
}

/// `s` as a TOML basic string on one line: quotes, backslashes and control characters escaped.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `["a", "b"]`: each item quoted.
pub fn list(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().map(|i| quote(i)).collect();
    format!("[{}]", quoted.join(", "))
}

#[cfg(test)]
mod tests;
