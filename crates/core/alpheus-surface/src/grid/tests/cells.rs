//! Tests of the grid: `write`, widths and truncation, blocks, zones and the style codes.

use crate::grid::cell::CONT;
use crate::grid::group::Group;
use crate::grid::group_kind::GroupKind;
use crate::grid::hue::Hue;
use crate::grid::style::Style;
use crate::grid::text_width;
use crate::grid::tint::Tint;
use crate::grid::truncate::{truncate, truncate_middle};

/// The tests need no target of their own.
type Grid = crate::grid::cells::Grid<()>;

/// The ring's removal keeps the row's nudge.
#[test]
fn without_edges_keeps_the_nudge() {
    let mut g = Grid::empty(5);
    g.set_nudge(-3);
    assert_eq!(g.without_edges().nudge(), -3);
}

/// A block is kept cut to the grid; an empty one is dropped. A fresh grid has none, and its
/// right-hand side starts past its last cell.
#[test]
fn groups_are_cut_to_the_grid_and_empty_ones_dropped() {
    let mut g = Grid::empty(10);
    assert_eq!((g.groups(), g.split()), (&[][..], 10));
    let clock = |start, end| Group { kind: GroupKind::Clock, start, end, hue: None };
    g.group(clock(2, 5));
    g.group(clock(4, 4));
    g.group(clock(8, 30));
    g.group(clock(12, 30));
    assert_eq!(g.groups(), &[clock(2, 5), clock(8, 10)]);
    g.set_split(40);
    assert_eq!(g.split(), 10, "cut to the grid too");
    assert_eq!(g.without_edges().groups(), &[], "a boxed row carries no block");
}

#[test]
fn bold_text_has_its_own_code() {
    let mut g = Grid::empty(3);
    g.write(0, 3, "ab", Style::BOLD);
    assert_eq!(g.styles(), "NN.");
    assert!(Style::BOLD.bold && Style::BOLD.fg == Tint::Fg && Style::BOLD.bg == Tint::Bg);
}

/// Every style has its own snapshot letter: a snapshot never confuses two roles.
#[test]
fn every_style_has_its_own_code() {
    let all = [
        (Style::NORMAL, '.'),
        (Style::MUTED, 'm'),
        (Style::ACTIVE, 'A'),
        (Style::SELECTED, 'S'),
        (Style::SURFACE, 's'),
        (Style::ERROR, 'e'),
        (Style::WARN, 'w'),
        (Style::URGENT, 'u'),
        (Style::BOLD_ACCENT, 'G'),
        (Style::ACCENT, 'a'),
        (Style::ACCENT2, 'b'),
        (Style::BOLD, 'N'),
        (Style::hue(Hue::Red), 'r'),
        (Style::hue(Hue::Orange), 'o'),
        (Style::hue(Hue::Yellow), 'y'),
        (Style::hue(Hue::Green), 'g'),
        (Style::hue(Hue::Cyan), 'c'),
        (Style::hue(Hue::Blue), 'B'),
        (Style::hue(Hue::Purple), 'p'),
    ];
    for (s, c) in all {
        assert_eq!(s.code(), c, "{s:?}");
    }
    let mut codes: Vec<char> = all.iter().map(|(s, _)| s.code()).collect();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), all.len(), "two styles share a letter");
    assert_eq!(Style::ACTIVE, Style { fg: Tint::OnAccent, bg: Tint::AccentContainer, bold: false }, "the active workspace");
    assert_eq!(Style::SELECTED, Style { fg: Tint::Fg, bg: Tint::Selection, bold: false }, "the selection row");
}

#[test]
fn write_keeps_the_text_and_its_styles() {
    let mut g = Grid::empty(8);
    let x = g.write(1, 8, "ab", Style::ACTIVE);
    assert_eq!(x, 3);
    g.write(x, 8, "cd", Style::MUTED);
    assert_eq!(g.text(), " abcd   ");
    assert_eq!(g.styles(), ".AAmm...");
}

#[test]
fn never_outside_the_grid() {
    let mut g = Grid::empty(5);
    assert_eq!(g.write(3, 99, "abcdef", Style::NORMAL), 5);
    assert_eq!(g.text(), "   ab");
    assert_eq!(g.write(9, 99, "x", Style::NORMAL), 9, "start outside the grid: nothing written");
    let mut empty = Grid::empty(0);
    empty.write(0, 10, "abc", Style::NORMAL);
    assert_eq!(empty.text(), "");
}

#[test]
fn wide_characters_and_controls() {
    let mut g = Grid::empty(6);
    assert_eq!(g.write(0, 6, "a日本語", Style::NORMAL), 5, "the third wide character does not fit");
    assert_eq!(g.text(), "a日本 ");
    assert_eq!(g.cells()[2].ch, CONT);
    let mut g = Grid::empty(8);
    g.write(0, 8, "a\tb\nc\u{1b}[e\u{301}", Style::NORMAL);
    // The decomposed "e" + combining accent is
    // recomposed to NFC ("é") before writing, like the rest of the text.
    assert_eq!(g.text(), "a b c [é", "controls as spaces, decomposed accent recomposed");
    assert_eq!(text_width("🦀日a"), 5);
}

#[test]
fn inner_end_bound_respected() {
    // Bites on `let end = end.min(self.width());`: replacing it with
    // `let end = self.width();` (ignoring the parameter) leaves these
    // two assertions red.
    assert_eq!(Grid::empty(8).write(0, 3, "abcdef", Style::NORMAL), 3);
    let mut g = Grid::empty(8);
    g.write(0, 3, "abcdef", Style::NORMAL);
    assert_eq!(g.text(), "abc     ");

    // A wide character that doesn't fit in an inner bound (not only the
    // whole grid).
    assert_eq!(Grid::empty(4).write(0, 2, "a日", Style::NORMAL), 1);
}

#[test]
fn a_wide_character_is_never_cut_in_half() {
    // Overwriting the first half of a wide character with a narrow one
    // must blank its continuation, or it stays shown alone.
    let mut g = Grid::empty(4);
    g.write(1, 4, "日", Style::NORMAL);
    g.write(1, 4, "a", Style::NORMAL);
    assert_eq!(g.cells()[2].ch, ' ', "the continuation of the cleared 日 must not remain");
    assert_eq!(g.text(), " a  ");

    // Writing directly on the `CONT` cell must blank the wide character
    // to its left, or it visually overflows onto the new cell.
    let mut g = Grid::empty(4);
    g.write(1, 4, "日", Style::NORMAL);
    g.write(2, 4, "b", Style::NORMAL);
    assert_eq!(g.cells()[1].ch, ' ', "the 日 whose continuation is overwritten must not remain");
    assert_eq!(g.text(), "  b ");

    // A wide character written over the start of another wide character
    // covers that start with its own continuation: the continuation of
    // the old one, right after, must be blanked.
    let mut g = Grid::empty(4);
    g.write(1, 4, "日", Style::NORMAL);
    g.write(0, 4, "本", Style::NORMAL);
    assert_eq!(g.cells()[2].ch, ' ', "the continuation of the covered 日 must not remain");
    assert_eq!(g.text(), "本  ");
}

#[test]
fn unicode_separators_as_controls() {
    // U+2028 (line separator) and U+2029 (paragraph separator) have a
    // width of 1 according to unicode-width without being `is_control`:
    // treated like controls, as a space, not shown as-is.
    assert_eq!(text_width("a\u{2028}b\u{2029}"), 4);
    let mut g = Grid::empty(4);
    g.write(0, 4, "a\u{2028}b\u{2029}", Style::NORMAL);
    assert_eq!(g.text(), "a b ");
}

#[test]
fn a_text_too_long_ends_with_an_ellipsis() {
    assert_eq!(truncate("Bonjour", 5), "Bonj…");
    assert_eq!(truncate("Bonjour", 7), "Bonjour");
    assert_eq!(truncate("日本語", 4), "日…");
    assert_eq!(truncate("abc", 0), "");
    assert_eq!(truncate("abc", 1), "…");
    // The middle is what goes: both ends stay, within `max` cells.
    assert_eq!(truncate_middle("/home/user/Documents", 20), "/home/user/Documents");
    assert_eq!(truncate_middle("/home/user/Documents/Projects", 11), "/home…jects");
    assert_eq!(truncate_middle("abc", 0), "");
    assert_eq!(truncate_middle("abc", 1), "…");
    assert!(text_width(&truncate_middle("日本語日本語日本語", 8)) <= 8);
    assert!(truncate_middle("日本語日本語日本語", 8).contains('…'));
    assert!(text_width(&truncate("🦀🦀🦀🦀", 5)) <= 5);
}

#[test]
fn a_decomposed_accent_is_recomposed_before_it_is_drawn() {
    // "e\u{301}lan": a decomposed "e" (e + combining acute accent) must
    // be written recomposed to NFC, like a title from macOS.
    let mut g = Grid::empty(6);
    let x = g.write(0, 6, "e\u{301}lan", Style::NORMAL);
    assert_eq!(g.text(), "élan  ");
    assert_eq!(x, 4);
    assert_eq!(text_width("e\u{301}lan"), 4);
    assert_eq!(truncate("Ame\u{301}lie", 4), "Amé…");
    // Bites on the fast return path of `truncate` (text that already
    // fits): leaving it without going through `nfc_chars` would leave
    // "e\u{301}lan" as-is (decomposed), even though its width is
    // unchanged.
    assert_eq!(truncate("e\u{301}lan", 10), "élan");
}

#[test]
fn combining_mark_without_precomposed_form_always_skipped() {
    // "q" has no precomposed form with the acute accent: the combining
    // mark keeps its own place in the stream, and is skipped for its width.
    let mut g = Grid::empty(4);
    g.write(0, 4, "q\u{301}x", Style::NORMAL);
    assert_eq!(g.text(), "qx  ");
    assert_eq!(text_width("q\u{301}x"), 2);
}

#[test]
fn a_text_already_composed_is_left_as_it_is() {
    // A title already in NFC (accents and CJK) is written through unchanged.
    let mut g = Grid::empty(8);
    g.write(0, 8, "é日本", Style::NORMAL);
    assert_eq!(g.text(), "é日本   ");
    assert_eq!(text_width("é日本"), 5);
}
