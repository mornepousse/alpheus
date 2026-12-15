//! The emoji table behind the `:` prefix: one read-only `&'static str` of `<emoji>\t<name>` lines
//! generated from Unicode's `emoji-test.txt` (see `table.rs`; the data's notice is in NOTICE). A row
//! of the list is the byte offset of its line. Pure: no thread, no command, nothing can panic.

mod fold;
mod line;
mod table;
#[cfg(test)]
mod tables;

pub use fold::fold;

use table::TABLE;

/// The three sets of the picker, in ranking order (the derive order). `Nerd` joins with its table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Set {
    Emoji,
    Unicode,
}

/// A hit of the ranking: the byte offsets of the row's English and French lines, and whether the
/// French name was the one that matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Row {
    pub set: Set,
    pub en: u32,
    pub fr: u32,
    pub french: bool,
}

/// One parsed line of a table (see `line.rs` for the format); every field borrows the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Line<'a> {
    pub symbol: &'a str,
    pub name: &'a str,
    pub keywords: &'a str,
    pub folded: &'a str,
    pub tone: bool,
}

impl Line<'_> {
    /// The folded name and keywords (`|`-joined), or the plain ones when the line has no folded text.
    pub fn search(&self) -> (&str, &str) {
        if self.folded.is_empty() { (self.name, self.keywords) } else { self.folded.split_once('|').unwrap_or((self.folded, "")) }
    }
}

/// `(emoji, name)` of one line (without its newline), `None` for anything but `<emoji>\t<name>`.
fn parse(line: &'static str) -> Option<(&'static str, &'static str)> {
    let (emoji, name) = line.split_once('\t')?;
    (!emoji.is_empty() && !name.is_empty()).then_some((emoji, name))
}

/// Every line as (byte offset of the line, emoji, name), in the table's order.
pub fn entries() -> impl Iterator<Item = (usize, &'static str, &'static str)> {
    let mut offset = 0;
    TABLE.split_inclusive('\n').filter_map(move |line| {
        let start = offset;
        offset += line.len();
        parse(line.trim_end_matches('\n')).map(|(emoji, name)| (start, emoji, name))
    })
}

/// The line starting at `offset`; `None` unless `offset` starts one.
pub fn at(offset: usize) -> Option<(&'static str, &'static str)> {
    if offset > 0 && TABLE.as_bytes().get(offset - 1) != Some(&b'\n') {
        return None;
    }
    parse(TABLE.get(offset..)?.split('\n').next()?)
}

#[cfg(test)]
mod tests;
