//! The line format of the symbol tables and the readers over a table. English:
//! `symbol\tname\tkeywords\tfolded\tflags\n`; French: `symbol\tname\tkeywords\tfolded\n`.
//! `keywords` are stored already folded (they are never shown), joined by `|`, without any that
//! equals the folded name; `folded` is the folded name, empty when it is the name itself. Pure:
//! text in, slices out, nothing can panic.

use super::Line;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_reads_both_widths() {
        let en = parse("👍\tthumbs up\tup|yes\t\tt").unwrap();
        assert_eq!((en.symbol, en.name, en.keywords, en.folded, en.tone), ("👍", "thumbs up", "up|yes", "", true));
        let fr = parse("👍\tpouce levé\tpouce\tpouce leve").unwrap();
        assert_eq!((fr.name, fr.keywords, fr.folded, fr.tone), ("pouce levé", "pouce", "pouce leve", false));
        assert!(!parse("😀\tgrinning face\tface\t\t").unwrap().tone);
        assert_eq!(parse("😀\tgrinning face\tface"), None);
        assert_eq!(parse("\tname\tkw\t\t"), None);
        assert_eq!(parse("a\tb\tc\td\te\tf"), None);
        // A French row CLDR does not cover.
        assert_eq!(parse("😀\t\t\t").map(|l| l.name), Some(""));
    }

    #[test]
    fn search_prefers_the_folded_text() {
        let l = parse("→\tflèche droite\tfleche|direction\tfleche droite\t").unwrap();
        assert_eq!(l.search(), ("fleche droite", "fleche|direction"));
        let plain = parse("→\trightwards arrow\tarrow\t\t").unwrap();
        assert_eq!(plain.search(), ("rightwards arrow", "arrow"));
    }

    #[test]
    fn at_reads_line_starts_only() {
        const T: &str = "a\tone\tx\t\t\nb\ttwo\ty\t\tt\n";
        assert_eq!(at(T, 0).map(|l| l.symbol), Some("a"));
        let second = u32::try_from(T.find("b\t").unwrap()).unwrap();
        assert_eq!(at(T, second).map(|l| l.symbol), Some("b"));
        assert_eq!(at(T, 1), None);
        // Inside a line, at a field start that would parse as a line of its own.
        assert_eq!(at(T, u32::try_from(T.find("one").unwrap()).unwrap()), None);
        assert_eq!(at(T, u32::try_from(T.len()).unwrap()), None);
        assert_eq!(at(T, u32::try_from(T.len()).unwrap() + 5), None);
        let all: Vec<u32> = lines(T).map(|(o, _)| o).collect();
        assert_eq!(all, [0, second]);
    }
}
