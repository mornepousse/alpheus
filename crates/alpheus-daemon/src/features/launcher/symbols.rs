//! The symbol tables behind the `:` prefix: read-only `&'static str`s of generated lines (see
//! `tables.rs` and `line.rs`; the data's notice is in NOTICE). A row of the list is the byte offset
//! of its line. Pure: no thread, no command, nothing can panic.

mod fold;
mod line;
mod rank;
mod tables;
mod tone;

pub use fold::fold;
pub use rank::{Table, rank};
pub use tone::with_tone;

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
    /// The folded name and the folded keywords (`|`-joined; the line stores them folded).
    pub fn search(&self) -> (&str, &str) {
        (if self.folded.is_empty() { self.name } else { self.folded }, self.keywords)
    }
}

/// Every row of a set with its English and French line, in lockstep (the two tables have the same
/// lines, in the same order); a set without a French table yields `Line::default()`. The offsets
/// count every line, so this relies on every line parsing (the tables' tests check that).
pub fn rows(set: Set) -> impl Iterator<Item = (Row, Line<'static>, Line<'static>)> {
    let (en, fr) = tables::table(set);
    let mut french = line::lines(fr);
    line::lines(en).map(move |(en_offset, en_line)| {
        let (fr_offset, fr_line) = french.next().unwrap_or_default();
        (Row { set, en: en_offset, fr: fr_offset, french: false }, en_line, fr_line)
    })
}

/// The English line of a row.
pub fn line(row: Row) -> Option<Line<'static>> {
    line::at(tables::table(row.set).0, row.en)
}

/// The French line of a row.
pub fn line_fr(row: Row) -> Option<Line<'static>> {
    line::at(tables::table(row.set).1, row.fr)
}

/// The static tables of every set, in the order of `Set`.
pub fn tables() -> [Table; 2] {
    [Set::Emoji, Set::Unicode].map(|set| {
        let (en, fr) = tables::table(set);
        Table { set, en, fr }
    })
}

/// The line a row shows: the French one when that is the language that matched and it has a name
/// (a row CLDR does not cover has none), else the English one.
pub fn shown(row: Row) -> Option<Line<'static>> {
    line_fr(row).filter(|l| row.french && !l.name.is_empty()).or_else(|| line(row))
}
