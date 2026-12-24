//! `Parse`, the state one walk's parsers share.

use crate::tools::Binds;
use crate::tools::binds::bind::Bind;
use crate::tools::binds::dialect::Dialect;
use crate::tools::binds::limits::MAX_BINDS;
use crate::tools::binds::limits::MAX_GROUPS;
use crate::tools::binds::limits::MAX_LINE;
use crate::tools::binds::limits::MAX_VAR;
use crate::tools::binds::limits::MAX_VARS;

/// The parse state the dialects fill, carried across the files of one load.
pub(crate) struct Parse {
    pub(crate) dialect: Dialect,
    pub(crate) out: Binds,
    /// Variables defined so far (`env=NAME,value`), first definition first.
    pub(crate) vars: Vec<(String, String)>,
    /// The current file's index in `out.files`.
    file: usize,
    /// The current group: its name, and its index once a bind made it exist.
    group_name: String,
    group: Option<usize>,
    /// The comment line right above the current line, when there is one.
    pub(crate) above: Option<String>,
}

impl Parse {
    pub(super) fn new(dialect: Dialect) -> Parse {
        Parse { dialect, out: Binds::default(), vars: Vec::new(), file: 0, group_name: String::new(), group: None, above: None }
    }

    fn default_group(&self) -> &'static str {
        match self.dialect {
            Dialect::Mango => "General",
            Dialect::Sway => "Default",
        }
    }

    /// A new file starts in the default group, with no comment above.
    pub(super) fn start_file(&mut self, name: String) {
        self.file = self.out.files.len();
        self.out.files.push(clean(&name));
        self.open_group(self.default_group().to_string());
        self.above = None;
    }

    /// Makes `name` the group of the next binds; it exists once a bind lands in it.
    pub(crate) fn open_group(&mut self, name: String) {
        self.group_name = clean(&name);
        self.group = None;
    }

    /// Makes `name` the group of the next binds, giving the name of the group it replaces.
    pub(crate) fn enter_group(&mut self, name: String) -> String {
        let before = std::mem::take(&mut self.group_name);
        self.open_group(name);
        before
    }

    /// A line cut to MAX_LINE bytes (counted when cut).
    pub(crate) fn cut_line<'t>(&mut self, line: &'t str) -> &'t str {
        if line.len() <= MAX_LINE {
            return line;
        }
        self.out.cut.lines += 1;
        let mut end = MAX_LINE;
        while !line.is_char_boundary(end) {
            end -= 1;
        }
        line.get(..end).unwrap_or_default()
    }

    /// Adds one bind to the current group (made to exist if it was only named).
    pub(crate) fn push(&mut self, combo: String, description: String, command: String) {
        if self.out.binds.len() >= MAX_BINDS {
            self.out.cut.binds += 1;
            return;
        }
        let group = match self.group {
            Some(g) => g,
            None => {
                let g = match self.out.groups.iter().position(|n| *n == self.group_name) {
                    Some(g) => Some(g),
                    None if self.out.groups.len() < MAX_GROUPS => {
                        self.out.groups.push(self.group_name.clone());
                        Some(self.out.groups.len() - 1)
                    }
                    None => {
                        self.out.cut.groups += 1;
                        // Past the bound the binds stay in the group before, or the last one.
                        self.out.groups.len().checked_sub(1)
                    }
                };
                let g = g.unwrap_or(0);
                self.group = Some(g);
                g
            }
        };
        self.out.binds.push(Bind {
            combo: clean(&combo),
            description: clean(&description),
            command: clean(&command),
            group,
            file: self.file,
        });
    }

    /// Defines `name` as `value` (a later definition replaces an earlier one); a name or value past
    /// MAX_VAR bytes, or a new name past MAX_VARS, is ignored and counted.
    pub(crate) fn define(&mut self, name: &str, value: &str) {
        if name.len() > MAX_VAR || value.len() > MAX_VAR {
            self.out.cut.vars += 1;
            return;
        }
        let full = self.vars.len() >= MAX_VARS;
        match self.vars.iter_mut().find(|(n, _)| n == name) {
            Some(var) => value.clone_into(&mut var.1),
            None if full => self.out.cut.vars += 1,
            None => self.vars.push((name.to_string(), value.to_string())),
        }
    }

    /// The longest defined variable name `text` starts with.
    fn longest_var_at<'t>(&self, text: &'t str) -> Option<&'t str> {
        let n = self.vars.iter().map(|(n, _)| n).filter(|n| !n.is_empty() && text.starts_with(n.as_str())).map(String::len).max()?;
        text.get(..n)
    }

    /// `text` with each `$NAME` or `${NAME}` defined in `vars` replaced; others kept. The result
    /// is cut at MAX_LINE.
    pub(crate) fn expand(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find('$') {
            out.push_str(rest.get(..at).unwrap_or_default());
            let after = rest.get(at + 1..).unwrap_or_default();
            let (name, len) = match after.strip_prefix('{') {
                Some(inner) => match inner.find('}') {
                    Some(close) => (inner.get(..close).unwrap_or_default(), close + 2),
                    None => ("", 0),
                },
                // Sway tries the defined names longest first (`$ws-1`, and `$modx` is `$mod` then
                // `x`); Mango's names are a run of letters, digits and `_`.
                None if self.dialect == Dialect::Sway => match self.longest_var_at(after) {
                    Some(n) => (n, n.len()),
                    None => {
                        let len = word_len(after);
                        (after.get(..len).unwrap_or_default(), len)
                    }
                },
                None => {
                    let len = word_len(after);
                    (after.get(..len).unwrap_or_default(), len)
                }
            };
            match self.vars.iter().find(|(n, _)| !name.is_empty() && n == name) {
                Some((_, value)) => out.push_str(value),
                None => {
                    out.push('$');
                    out.push_str(after.get(..len).unwrap_or_default());
                }
            }
            rest = after.get(len..).unwrap_or_default();
            if out.len() > MAX_LINE {
                break;
            }
        }
        out.push_str(rest);
        if out.len() > MAX_LINE {
            let mut end = MAX_LINE;
            while !out.is_char_boundary(end) {
                end -= 1;
            }
            out.truncate(end);
        }
        out
    }
}

/// The length of the run of letters, digits and `_` `text` starts with.
fn word_len(text: &str) -> usize {
    text.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(text.len())
}

/// Text from a config file made safe to draw: control characters, escape sequences and
/// bidirectional overrides dropped (the file is the user's, but a pasted line can hold them).
fn clean(text: &str) -> String {
    alpheus_common::text::clean_line(text, MAX_LINE)
}
