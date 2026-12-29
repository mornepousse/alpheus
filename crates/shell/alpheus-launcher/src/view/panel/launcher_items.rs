//! The rows of the launcher's list that need more than a name: a symbol and a process.

use crate::state::launcher::Launcher;
use crate::view::glyph_check::GlyphCheck;
use crate::view::rows::memory_text;
use crate::view::sheet::tile::Tile;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::text_width;
use alpheus_launcher_kit::processes::sig::Sig;
use alpheus_launcher_kit::symbols;
use alpheus_launcher_kit::symbols::row::Row;
use alpheus_launcher_kit::symbols::set::Set;
use alpheus_paint::glyphs::shaped_glyph::is_ignorable;
use std::borrow::Cow;

/// What a symbol row says it is.
fn set_label(set: Set) -> &'static str {
    match set {
        Set::Emoji => "emoji",
        Set::Unicode => "symbol",
        Set::Nerd => "nerd font",
    }
}

/// A symbol row: no tile, the symbol then the name in the language that matched (laid out so that
/// the names of narrow and wide symbols start in one column), what it is, and for a Unicode symbol
/// its code point in `note`. A symbol the fonts lack dims its name and shows its first code point
/// whatever its set, then ` …` when it has more.
pub(super) fn symbol_item<'a>(
    row: Row,
    (note, name_style): (&mut Option<Cow<'a, str>>, &mut Style),
    glyphs: &mut dyn GlyphCheck,
) -> (Option<Tile>, Cow<'a, str>, Option<Cow<'a, str>>) {
    let Some(l) = symbols::lookup::shown(row) else { return (None, Cow::Borrowed(""), None) };
    let gap = if text_width(l.symbol) >= 2 { "  " } else { "   " };
    let missing = !glyphs.has_glyphs(l.symbol);
    if row.set != Set::Emoji || missing {
        // Variation selectors, joiners and skin tones are not code points of their own to show.
        let more = if l.symbol.chars().filter(|&c| !is_ignorable(c)).nth(1).is_some() { " …" } else { "" };
        let code = l.symbol.chars().next().map_or(0, u32::from);
        // A Nerd row names the icon set after its code point: the id's second segment (`nf-md-heart`).
        let icon_set = if row.set == Set::Nerd { l.name.split('-').nth(1).map(|s| format!(" {s}")) } else { None };
        *note = Some(Cow::Owned(format!("U+{code:04X}{more}{}", icon_set.unwrap_or_default())));
    }
    if missing {
        *name_style = Style::MUTED;
    }
    (None, Cow::Owned(format!("{}{gap}{}", l.symbol, l.name)), Some(set_label(row.set).into()))
}

/// A kill-list row: the name over the pid and memory; the question, or the mark of a signal sent.
pub(super) fn proc_item<'a>(
    l: &'a Launcher,
    i: usize,
    (note, name_style): (&mut Option<Cow<'a, str>>, &mut Style),
) -> (Option<Tile>, Cow<'a, str>, Option<Cow<'a, str>>) {
    match l.procs.get(i) {
        Some(p) if l.proc_question_key() == Some((p.pid, p.start)) => {
            *name_style = Style::WARN;
            (None, Cow::Owned(format!("Force kill {}? Enter again", p.name)), None)
        }
        Some(p) => {
            // A process that was sent a signal stays listed, dim, until the next read.
            if let Some(sig) = l.proc_mark(p.pid) {
                *name_style = Style::MUTED;
                *note = Some(if sig == Sig::Kill { "killed" } else { "asked to quit" }.into());
            }
            (None, Cow::Borrowed(&p.name[..]), Some(Cow::Owned(format!("{} · {}", p.pid, memory_text(p.rss_kb)))))
        }
        None => (None, Cow::Borrowed(""), None),
    }
}
