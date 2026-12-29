//! The line format of the symbol tables and the readers over a table. English:
//! `symbol\tname\tkeywords\tfolded\tflags\n`; French: `symbol\tname\tkeywords\tfolded\n`.
//! `keywords` are stored already folded (they are never shown), joined by `|`, without any that
//! equals the folded name; `folded` is the folded name, empty when it is the name itself. Pure:
//! text in, slices out, nothing can panic.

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

/// One line (without its newline), in either width; `None` for any other number of fields or an
/// empty symbol. A French line has no flags, so its `tone` is false.
pub fn parse(line: &str) -> Option<Line<'_>> {
    let mut fields = line.split('\t');
    let symbol = fields.next().filter(|s| !s.is_empty())?;
    let (name, keywords, folded) = (fields.next()?, fields.next()?, fields.next()?);
    let tone = match (fields.next(), fields.next()) {
        (None, _) => false,
        (Some(flags), None) => flags == "t",
        _ => return None,
    };
    Some(Line { symbol, name, keywords, folded, tone })
}

/// Every line as (byte offset of the line, line), in the table's order.
#[cfg(any(test, feature = "testing"))]
pub(super) fn lines(table: &'static str) -> impl Iterator<Item = (u32, Line<'static>)> {
    let mut offset = 0;
    table.split_inclusive('\n').filter_map(move |line| {
        let start = offset;
        offset += line.len();
        parse(line.trim_end_matches('\n')).map(|l| (u32::try_from(start).unwrap_or(u32::MAX), l))
    })
}

/// The line starting at `offset`; `None` unless `offset` starts one.
pub fn at(table: &'static str, offset: u32) -> Option<Line<'static>> {
    let offset = offset as usize;
    if offset > 0 && table.as_bytes().get(offset - 1) != Some(&b'\n') {
        return None;
    }
    parse(table.get(offset..)?.split('\n').next()?)
}
