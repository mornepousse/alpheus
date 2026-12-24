//! The symbol tables behind the `:` prefix: read-only `&'static str`s of generated lines (see
//! `tables/mod.rs` and `line.rs`; the data's notice is in NOTICE). A row of the list is the byte offset
//! of its line. Pure: no thread, no command, nothing can panic.

mod fold;
pub mod line;
mod tables;
mod tone;

use alpheus_config::bar::bar_config::FontConfig;

pub use fold::fold;
pub use tone::with_tone;

/// The three sets of the picker, in ranking order (the derive order).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Set {
    Emoji,
    Unicode,
    Nerd,
}

/// One set's English and French tables, line for line.
pub struct Table {
    pub set: Set,
    pub en: &'static str,
    pub fr: &'static str,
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
#[cfg(any(test, feature = "testing"))]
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

/// The static tables of every set, in the order of `Set`: the first two are always searched, the
/// Nerd one (the last) only when a Nerd Font is configured (`nerd_on`).
pub fn tables() -> [Table; 3] {
    [Set::Emoji, Set::Unicode, Set::Nerd].map(|set| {
        let (en, fr) = tables::table(set);
        Table { set, en, fr }
    })
}

/// Whether the Nerd glyphs are offered: the font family or one of its fallbacks is a Nerd Font
/// (its name says `Nerd Font`, or has the patcher's short `NF`, `NFM` or `NFP` as a whole word,
/// whatever the case). Read at each open; no font is loaded for it.
pub fn nerd_on(font: &FontConfig) -> bool {
    let named = |name: &str| {
        let lower = name.to_lowercase();
        lower.contains("nerd font") || lower.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "nf" | "nfm" | "nfp"))
    };
    named(&font.family) || font.fallback.iter().any(|f| named(f))
}

/// The line a row shows: the French one when that is the language that matched and it has a name
/// (a row CLDR does not cover has none), else the English one.
pub fn shown(row: Row) -> Option<Line<'static>> {
    line_fr(row).filter(|l| row.french && !l.name.is_empty()).or_else(|| line(row))
}

#[cfg(test)]
mod tests {
    use super::nerd_on;
    use alpheus_config::bar::bar_config::FontConfig;

    fn font(family: &str, fallback: &[&str]) -> FontConfig {
        FontConfig { family: family.into(), size: 14.0, fallback: fallback.iter().map(|f| (*f).into()).collect() }
    }

    #[test]
    fn nerd_detection() {
        assert!(nerd_on(&font("JetBrainsMono Nerd Font Mono", &[])));
        assert!(nerd_on(&font("Noto Sans Mono", &["DejaVu Sans Mono", "Symbols Nerd Font Mono"])));
        assert!(nerd_on(&font("jetbrainsmono nerd font", &[])));
        assert!(!nerd_on(&font("DejaVu Sans Mono", &[])));
        assert!(!nerd_on(&font("Noto Sans", &["Noto Emoji", "Symbols Nerd Mono"])));
        assert!(!nerd_on(&FontConfig { fallback: Vec::new(), family: "Noto Sans".into(), ..FontConfig::default() }));
        assert!(nerd_on(&FontConfig::default()), "the default family is a Nerd Font");
    }

    /// The short names the patcher gives (`NF`, `NFM`, `NFP`) count as whole words, in either case.
    #[test]
    fn short_nerd_names_are_whole_words() {
        assert!(nerd_on(&font("JetBrainsMono NF", &[])));
        assert!(nerd_on(&font("JetBrainsMono NFM", &[])));
        assert!(nerd_on(&font("Noto Sans Mono", &["JetBrainsMono nfp"])));
        assert!(nerd_on(&font("FiraCode-NF", &[])));
        assert!(!nerd_on(&font("NFL Sans", &[])));
        assert!(!nerd_on(&font("Infinity Mono", &[])));
        assert!(!nerd_on(&font("Mono NFX", &[])));
    }
}
