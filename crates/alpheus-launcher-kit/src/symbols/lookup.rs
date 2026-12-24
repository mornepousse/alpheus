//! The readers over the symbol tables: a row's lines, the tables themselves, whether the Nerd set is shown.

use super::line::{self, Line};
use super::row::Row;
use super::set::Set;
use super::table::Table;
use super::tables;
use alpheus_config::bar::bar_config::FontConfig;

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
