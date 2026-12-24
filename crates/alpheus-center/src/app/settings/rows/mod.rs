//! What a row of the Settings tab shows and what a step of it sends: pure functions over the
//! daemon's `Row` and the key's widget. A value travels as one line of TOML; this file reads it for
//! the screen (`display`) and prints the next one (`step`, `chooser_next`, `switch_value`).
//!
//! Never:
//! - ask or send anything: the tab's own file does;
//! - read the saved file: only what the daemon said in its `settings` reply.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

use alpheus_common::settings::keys::Key;
use alpheus_common::settings::keys::widget::Widget;
use alpheus_common::wire::settings::origin::Origin;
use alpheus_common::wire::settings::quote;
use alpheus_common::wire::settings::row::Row;

/// One row of a page as the screen shows it. The tag says where the value comes from, the hint
/// (under the selected row) what Reset goes back to, `dim` why the row is not live.
#[derive(Debug, Clone, PartialEq)]
pub struct RowView {
    pub key: &'static Key,
    /// The value as the person reads it (`on`, `22`, `off`, `Example Sans`).
    pub value: String,
    pub tag: Option<&'static str>,
    pub hint: String,
    pub dim: Option<&'static str>,
}

/// The row as the screen shows it.
pub fn row_view(key: &'static Key, row: &Row) -> RowView {
    let tag = match row.origin {
        Origin::Saved => Some("saved"),
        Origin::Stale => Some("not applied"),
        Origin::File => Some(key.file.name()),
        Origin::Default => None,
    };
    RowView { key, value: display(key, &row.value), tag, hint: hint(key, row), dim: None }
}

/// What Reset goes back to, and the file's own word when a saved value masks it. A stale row
/// shows the check's words.
fn hint(key: &Key, row: &Row) -> String {
    let file = key.file.name();
    let reset = match (&row.origin, &row.file_value) {
        (Origin::Saved | Origin::Stale, Some(f)) => {
            let f = display(key, f);
            format!("{file} says {f} · Reset: {f} from {file}")
        }
        (Origin::Saved | Origin::Stale, None) => format!("Reset: {}, the default", display(key, &row.value)),
        _ => String::new(),
    };
    match (&row.origin, &row.note) {
        (Origin::Stale, Some(note)) => format!("{note} · {reset}"),
        _ => reset,
    }
}

/// One-line TOML for the screen.
pub fn display(key: &Key, raw: &str) -> String {
    let raw = raw.trim();
    match key.widget {
        Widget::Switch => on_off(raw).to_string(),
        Widget::Slider { off, step, .. } => match raw.parse::<f64>() {
            Ok(v) if off == Some(v) => "off".into(),
            Ok(v) => number(v, step, false),
            Err(_) => raw.to_string(),
        },
        Widget::Chooser(_) => match raw {
            "true" | "false" => on_off(raw).to_string(),
            _ => unquote(raw).unwrap_or_else(|| raw.to_string()),
        },
        Widget::Text { .. } | Widget::Path => unquote(raw).unwrap_or_else(|| raw.to_string()),
        Widget::Words { .. } => format!("{} shown", list_of(raw).len()),
        Widget::Strings { .. } => match list_of(raw).len() {
            0 => "none".into(),
            n => n.to_string(),
        },
        Widget::Rules => match tables_in(raw) {
            0 => "none".into(),
            1 => "1 rule".into(),
            n => format!("{n} rules"),
        },
        Widget::NightLight => super::night::summary(raw),
    }
}

fn on_off(raw: &str) -> &'static str {
    if raw == "true" { "on" } else { "off" }
}

/// A number as the key prints it: as many decimals as its step has (none for a whole step), and
/// at least one when `float` (`font.size` reads `12.0`, never `12`).
pub fn number(v: f64, step: f64, float: bool) -> String {
    let mut decimals = 0;
    let mut s = step;
    while (s - s.round()).abs() > 1e-9 && decimals < 4 {
        s *= 10.0;
        decimals += 1;
    }
    if float {
        decimals = decimals.max(1);
    }
    format!("{v:.decimals$}")
}

/// The text of a TOML basic string (`"a\"b"`) or literal one (`'a'`); None when `raw` is neither.
pub fn unquote(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if let Some(lit) = raw.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
        return Some(lit.to_string());
    }
    let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next()? {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'b' => '\u{8}',
            'f' => '\u{c}',
            '"' => '"',
            '\\' => '\\',
            'u' => {
                let hex: String = chars.by_ref().take(4).collect();
                char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?
            }
            _ => return None,
        });
    }
    Some(out)
}

/// The strings of `["a", "b"]`; an array that is not one reads as empty.
pub fn list_of(raw: &str) -> Vec<String> {
    let Some(inner) = raw.trim().strip_prefix('[').and_then(|r| r.strip_suffix(']')) else { return Vec::new() };
    let (mut items, mut at, mut quoted, mut escaped) = (Vec::new(), 0, false, false);
    for (i, c) in inner.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ',' if !quoted => {
                items.extend(unquote(&inner[at..i]));
                at = i + 1;
            }
            _ => {}
        }
    }
    items.extend(unquote(&inner[at..]));
    items
}

/// How many inline tables an array holds (`[{ app = "x" }, { … }]`), braces inside strings aside.
fn tables_in(raw: &str) -> usize {
    let (mut n, mut depth, mut quoted, mut escaped) = (0, 0, false, false);
    for c in raw.chars() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '{' if !quoted => {
                if depth == 0 {
                    n += 1;
                }
                depth += 1;
            }
            '}' if !quoted => depth -= 1,
            _ => {}
        }
    }
    n
}

/// The next value of a slider, from what the row shows now (not from the daemon's last reply, so
/// a key held down sends 23, 24, 25): one step in `dir`, clamped to the bounds, with the `off`
/// value entered from the lowest step and left towards the lowest. None at an end.
pub fn step(key: &Key, shown: &str, dir: i8) -> Option<String> {
    let Widget::Slider { min, max, step, off } = key.widget else { return None };
    let cur = if shown == "off" { off? } else { shown.trim().parse::<f64>().ok()? };
    let at_off = off == Some(cur) && cur < min;
    let to = if at_off {
        if dir > 0 { min } else { return None }
    } else {
        let next = ((cur + f64::from(dir) * step) / step).round() * step;
        match off {
            Some(o) if next < min && o < min => o,
            _ => next.clamp(min, max),
        }
    };
    ((to - cur).abs() > 1e-9).then(|| number(to, step, step.fract() != 0.0))
}

/// The next word of a chooser, from the one shown; None at an end.
pub fn chooser_next(key: &Key, shown: &str, dir: i8) -> Option<String> {
    let Widget::Chooser(words) = key.widget else { return None };
    // A limit left alone (`unset`) is no word: either arrow picks one.
    let Some(at) = words.iter().position(|w| *w == shown) else {
        return (shown == "unset").then(|| (if dir > 0 { words.first() } else { words.last() }).map(|w| w.to_string())).flatten();
    };
    let to = at.checked_add_signed(isize::from(dir))?;
    words.get(to).map(|w| w.to_string())
}

/// The TOML of a chooser's word: a quoted string, except `on`/`off` choosers (a bool in the file).
pub fn chooser_value(key: &Key, word: &str) -> String {
    match key.widget {
        Widget::Chooser(["on", "off"]) => (word == "on").to_string(),
        _ => quote(word),
    }
}

/// The TOML of the opposite of a switch's shown state.
pub fn switch_value(shown: &str) -> String {
    (shown != "on").to_string()
}

#[cfg(test)]
mod tests;
