//! `Fields`, the `key value` lines of a body, each key known and seen once.

use crate::wire::lines::Lines;

/// The most fields (named lines) a body carries.
pub const MAX_FIELDS: usize = 16;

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
