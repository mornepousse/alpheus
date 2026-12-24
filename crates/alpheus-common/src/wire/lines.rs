//! `Lines`, a body read line by line, each line within its cap.

use crate::launcher_ipc::limits::MAX_FEATURE_BODY;

/// The longest line of a body, in bytes.
pub const MAX_LINE: usize = 4096;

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
