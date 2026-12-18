//! The bodies of the control center's feature replies (`battery`, `night-light`, `shield-devices`,
//! `voice`), between the daemon and the center, beside `displays::wire`. Line-based, std only.
//! Every size is checked as it is read: the body, each line, the number of fields; an unknown
//! field, a field twice, a count past its cap or a value out of its range is refused, never
//! guessed at.
//!
//! Never:
//! - carry a text as it came: what a body writes is checked by its encoder and again by its
//!   decoder, so no configuration or tool output can add a field to a line-based body;
//! - add a dependency: std only, like the socket protocol it travels on.
//!
//! See: docs/cli.md (the verbs), docs/features/control-center.md.

use crate::launcher_ipc::MAX_FEATURE_BODY;

pub mod battery;
pub mod night;
pub mod settings;
pub mod shield;
pub mod voice;

/// The longest line of a body, in bytes.
pub const MAX_LINE: usize = 4096;
/// The most fields (named lines) a body carries.
pub const MAX_FIELDS: usize = 16;

/// A body read line by line: `\n` ends a line, the last one may lack it, an empty line is refused.
pub struct Lines<'a> {
    rest: &'a str,
}

impl<'a> Lines<'a> {
    pub fn new(body: &'a str) -> Result<Lines<'a>, String> {
        if body.len() > MAX_FEATURE_BODY {
            return Err("body too large".into());
        }
        Ok(Lines { rest: body })
    }

    /// The next line; None at the end of the body.
    pub fn take(&mut self) -> Result<Option<&'a str>, String> {
        if self.rest.is_empty() {
            return Ok(None);
        }
        let (line, rest) = self.rest.split_once('\n').unwrap_or((self.rest, ""));
        if line.len() > MAX_LINE {
            return Err("line too long".into());
        }
        if line.is_empty() {
            return Err("empty line".into());
        }
        self.rest = rest;
        Ok(Some(line))
    }

    /// The next line, which must exist.
    pub fn need(&mut self, what: &str) -> Result<&'a str, String> {
        self.take()?.ok_or_else(|| format!("{what} is missing"))
    }

    /// Nothing may follow.
    pub fn end(&mut self) -> Result<(), String> {
        match self.take()? {
            None => Ok(()),
            Some(_) => Err("unexpected text after the body".into()),
        }
    }
}

/// `key value` lines, each key one of a known list and seen once.
pub struct Fields<'a, 'k> {
    pub lines: Lines<'a>,
    known: &'k [&'k str],
    seen: u32,
    count: usize,
}

impl<'a, 'k> Fields<'a, 'k> {
    pub fn new(lines: Lines<'a>, known: &'k [&'k str]) -> Fields<'a, 'k> {
        Fields { lines, known, seen: 0, count: 0 }
    }

    /// The next field as (its key's place in the known list, its value; empty when the line has
    /// none). None at the end of the body.
    pub fn field(&mut self) -> Result<Option<(usize, &'a str)>, String> {
        let Some(line) = self.lines.take()? else { return Ok(None) };
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        let Some(at) = self.known.iter().position(|k| *k == key) else {
            return Err("unknown field".into());
        };
        self.count += 1;
        if self.count > MAX_FIELDS || self.seen & (1 << at) != 0 {
            return Err(format!("field {key} twice or too many fields"));
        }
        self.seen |= 1 << at;
        Ok(Some((at, value)))
    }

    /// Whether the field at `at` was seen.
    pub fn has(&self, at: usize) -> bool {
        self.seen & (1 << at) != 0
    }
}

/// `yes` or `no`.
pub fn yes_no(s: &str) -> Result<bool, String> {
    match s {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err("expected yes or no".into()),
    }
}

/// `on` or `off`.
pub fn on_off(s: &str) -> Result<bool, String> {
    match s {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err("expected on or off".into()),
    }
}

/// A plain decimal number: digits only, at most `max`.
pub fn number(s: &str, max: u32) -> Result<u32, String> {
    if s.is_empty() || s.len() > 10 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err("expected a number".into());
    }
    s.parse::<u32>().ok().filter(|n| *n <= max).ok_or_else(|| "number out of range".to_string())
}

pub fn word(b: bool, yes: &'static str, no: &'static str) -> &'static str {
    if b { yes } else { no }
}
