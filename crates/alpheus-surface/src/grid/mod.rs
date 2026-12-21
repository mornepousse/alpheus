//! The grid of cells: what one screen shows, and where a click lands.
//!
//! A `Grid` is the bar as characters with their tints, written only through `Grid::write`, which is
//! what keeps a control character out of a cell and a wide character from being cut in half. It
//! also records each module's clickable zone and, under the block styles, the blocks
//! (`GroupKind`). This is the tested object: `painter` only copies it into pixels, and `layout`
//! builds it from the state.
//!
//! Never:
//! - let a text from outside into a cell unchecked: `write` cleans and measures it (`text.rs`
//!   cleans what an application sends before that);
//! - name a colour: a cell carries a role of the theme, never a value
//!   (`the_daemon_paints_with_roles_never_the_legacy_palette`);
//! - keep a zone for a module that drew nothing: a click must never reach a module that is not
//!   there (`every_click_on_a_full_bar_stays_on_the_allowlist` clicks every zone of a full bar).
//!
//! See: docs/ARCHITECTURE.md ("The core"), docs/features/bar.md, docs/features/themes.md (the
//! roles, the hues and the blocks).

use std::str::Chars;
use unicode_normalization::{IsNormalized, Recompositions, UnicodeNormalization, is_nfc_quick};
use unicode_width::UnicodeWidthChar;

/// A colour role, resolved per surface when painting (`painter::color`); see
/// docs/decisions.md ("The theme has 16 colour roles and 7 hues, and the frame colour is derived").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tint {
    /// The surface's own background: `bar_bg` on a bar, `popup_bg` on a popup or the launcher.
    Bg,
    Fg,
    FgDim,
    OnAccent,
    Accent,
    AccentContainer,
    Accent2,
    /// `pill_bg`: a raised cell of the bar (a visible, unfocused workspace).
    Pill,
    Selection,
    Warn,
    Error,
    Urgent,
    /// One of the theme's seven hues, for a module's icon or text.
    Hue(Hue),
}

/// The seven named hues of a theme (`Roles::hues`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hue {
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Purple,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Style {
    pub fg: Tint,
    pub bg: Tint,
    pub bold: bool,
}

impl Style {
    pub const NORMAL: Style = Style { fg: Tint::Fg, bg: Tint::Bg, bold: false };
    /// Secondary text, inactive items.
    pub const MUTED: Style = Style { fg: Tint::FgDim, bg: Tint::Bg, bold: false };
    /// The active item: the focused workspace, today, the launcher's mode and cursor.
    pub const ACTIVE: Style = Style { fg: Tint::OnAccent, bg: Tint::AccentContainer, bold: false };
    /// The selected row of a menu or of the launcher.
    pub const SELECTED: Style = Style { fg: Tint::Fg, bg: Tint::Selection, bold: false };
    pub const SURFACE: Style = Style { fg: Tint::Fg, bg: Tint::Pill, bold: false };
    pub const ERROR: Style = Style { fg: Tint::Error, bg: Tint::Bg, bold: false };
    /// Low battery, a degraded state.
    pub const WARN: Style = Style { fg: Tint::Warn, bg: Tint::Bg, bold: false };
    /// An urgent workspace.
    pub const URGENT: Style = Style { fg: Tint::Urgent, bg: Tint::Bg, bold: false };
    pub const BOLD_ACCENT: Style = Style { fg: Tint::Accent, bg: Tint::Bg, bold: true };
    /// Accent without bold: a live link.
    pub const ACCENT: Style = Style { fg: Tint::Accent, bg: Tint::Bg, bold: false };
    /// The second accent: checks and radios in menus.
    pub const ACCENT2: Style = Style { fg: Tint::Accent2, bg: Tint::Bg, bold: false };
    /// Bold text in the foreground colour: a notification's summary.
    pub const BOLD: Style = Style { fg: Tint::Fg, bg: Tint::Bg, bold: true };

    /// A module's icon or text in one of the theme's hues, on the surface's background.
    pub const fn hue(h: Hue) -> Style {
        Style { fg: Tint::Hue(h), bg: Tint::Bg, bold: false }
    }

    /// Letter code for snapshots.
    pub fn code(self) -> char {
        match self {
            Style::NORMAL => '.',
            Style::MUTED => 'm',
            Style::ACTIVE => 'A',
            Style::SELECTED => 'S',
            Style::SURFACE => 's',
            Style::ERROR => 'e',
            Style::WARN => 'w',
            Style::URGENT => 'u',
            Style::BOLD_ACCENT => 'G',
            Style::ACCENT => 'a',
            Style::ACCENT2 => 'b',
            Style::BOLD => 'N',
            Style { fg: Tint::Hue(h), bg: Tint::Bg, bold: false } => match h {
                Hue::Red => 'r',
                Hue::Orange => 'o',
                Hue::Yellow => 'y',
                Hue::Green => 'g',
                Hue::Cyan => 'c',
                Hue::Blue => 'B',
                Hue::Purple => 'p',
            },
            _ => '?',
        }
    }
}

/// Second cell of a wide character: nothing to draw.
pub const CONT: char = '\0';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub style: Style,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone<T> {
    pub start: u16,
    /// Excluded.
    pub end: u16,
    pub target: T,
}

/// A block of the bar: the modules one style draws as one shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    Workspaces,
    Title,
    /// Sound, network, Bluetooth, battery: those present.
    Status,
    /// CPU, RAM, temperature.
    Resources,
    Tray,
    Clock,
    Launcher,
    /// The media module: a block of its own.
    Media,
    /// The privacy indicators: a block of its own.
    Privacy,
    /// The Shield glyph: a block of its own.
    Shield,
    /// The failed-units count: a block of its own.
    Failed,
    /// The power button: a block of its own.
    Power,
    /// The focus timer's chip: a block of its own.
    Timer,
}

/// One block: cells [start, end) of the bar's grid, its pads included under the block styles;
/// `hue`, its first module's hue (`pills`), None when that module has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    pub kind: GroupKind,
    pub start: u16,
    /// Excluded.
    pub end: u16,
    pub hue: Option<Hue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid<T> {
    cells: Vec<Cell>,
    zones: Vec<Zone<T>>,
    /// The bar's blocks, left to right; empty under `flat` (nothing paints them) and on every
    /// other surface.
    groups: Vec<Group>,
    /// First column of the bar's right-hand side: where the free space ends (the grid's width
    /// when there is none).
    split: u16,
    /// `notch`: the clock's block was laid out centred on the bar, out of the order (`Grid::group`
    /// of kind `Clock` is then the notch's tab, between the two sides).
    centred: bool,
    /// Eighths of a row (`list::EIGHTHS`) this row, in a `Boxed`, is drawn below its slot.
    nudge: i16,
}

/// C0/C1 controls, and Unicode line/paragraph separators (U+2028, U+2029):
/// a width of 1 according to `unicode-width`, but nothing to show as-is in a
/// cell. Treated the same everywhere (`char_width` and `Grid::write`) so
/// they never disagree on their width.
fn is_displayed_control(c: char) -> bool {
    c.is_control() || c == '\u{2028}' || c == '\u{2029}'
}

/// Displayed width: a control character (or treated as one, see
/// `is_displayed_control`) becomes a space (1), a combining mark takes no
/// cell (0), CJK and emoji take 2.
pub fn char_width(c: char) -> u16 {
    if is_displayed_control(c) { 1 } else { c.width().unwrap_or(0) as u16 }
}

/// Iterates the characters of `s` recomposed to NFC (decomposed accents,
/// coming from macOS for example, recomposed to precomposed form):
/// `text_width`, `truncate` and `Grid::write` all three see this same text,
/// so the announced width stays what is actually written. A combining mark
/// with no precomposed form (e.g. `q\u{301}`) cannot be recomposed: it stays
/// alone in the stream, and so is always skipped further on (width 0),
/// so the text still reads as it was written.
enum NfcChars<'a> {
    /// `s` is already NFC (the case of nearly all titles): no allocation, we
    /// read its characters directly.
    Direct(Chars<'a>),
    /// `s` is decomposed: we go through the recomposition iterator (still
    /// without an intermediate `String`).
    Recompose(Recompositions<Chars<'a>>),
}

impl<'a> Iterator for NfcChars<'a> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        match self {
            NfcChars::Direct(it) => it.next(),
            NfcChars::Recompose(it) => it.next(),
        }
    }
}

fn nfc_chars(s: &str) -> NfcChars<'_> {
    if is_nfc_quick(s.chars()) == IsNormalized::Yes { NfcChars::Direct(s.chars()) } else { NfcChars::Recompose(s.nfc()) }
}

pub fn text_width(s: &str) -> u16 {
    nfc_chars(s).map(char_width).fold(0u16, u16::saturating_add)
}

/// `s` cut to `max` cells, ending with "…" if it was cut.
pub fn truncate(s: &str, max: u16) -> String {
    if text_width(s) <= max {
        // Already an allocation anyway (we return a `String`): we recompose
        // here too, to stay consistent with `write`.
        return nfc_chars(s).collect();
    }
    if max == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut l = 0u16;
    for c in nfc_chars(s) {
        let w = char_width(c);
        if l.saturating_add(w) > max - 1 {
            break;
        }
        out.push(c);
        l += w;
    }
    out.push('…');
    out
}

/// `s` cut to `max` cells in the middle, "…" in its place: both ends stay (a path's root and its
/// last folder). Whole characters only, so a wide one that straddles the cut is left out.
pub fn truncate_middle(s: &str, max: u16) -> String {
    if text_width(s) <= max {
        return nfc_chars(s).collect();
    }
    if max == 0 {
        return String::new();
    }
    let room = max - 1;
    let (head, tail) = (room.div_ceil(2), room / 2);
    let mut out = String::new();
    let mut l = 0u16;
    for c in nfc_chars(s) {
        let w = char_width(c);
        if l.saturating_add(w) > head {
            break;
        }
        out.push(c);
        l += w;
    }
    out.push('…');
    let chars: Vec<char> = nfc_chars(s).collect();
    let mut at = chars.len();
    let mut l = 0u16;
    while let Some(c) = at.checked_sub(1).and_then(|i| chars.get(i)) {
        let w = char_width(*c);
        if l.saturating_add(w) > tail {
            break;
        }
        l += w;
        at -= 1;
    }
    out.extend(chars.iter().skip(at));
    out
}

impl<T> Grid<T> {
    pub fn empty(columns: u16) -> Grid<T> {
        Grid {
            cells: vec![Cell { ch: ' ', style: Style::NORMAL }; columns as usize],
            zones: Vec::new(),
            groups: Vec::new(),
            split: columns,
            centred: false,
            nudge: 0,
        }
    }

    /// Draws the row `eighths` eighths of a row below its slot (negative: above).
    pub fn set_nudge(&mut self, eighths: i16) {
        self.nudge = eighths;
    }

    pub fn nudge(&self) -> i16 {
        self.nudge
    }

    pub fn width(&self) -> u16 {
        self.cells.len() as u16
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// The grid without its first and last cell (nothing at all when narrower than 3 cells);
    /// zones are not kept.
    pub fn without_edges(&self) -> Grid<T> {
        let inner = self.cells.get(1..self.cells.len().saturating_sub(1)).unwrap_or(&[]);
        Grid { cells: inner.to_vec(), zones: Vec::new(), groups: Vec::new(), split: inner.len() as u16, centred: false, nudge: self.nudge }
    }

    pub fn zones(&self) -> &[Zone<T>] {
        &self.zones
    }

    /// Writes `text` at `col`, never past `end` (excluded) nor the grid;
    /// returns the next column. A wide character that no longer fits is not
    /// cut in half.
    pub fn write(&mut self, col: u16, end: u16, text: &str, style: Style) -> u16 {
        let end = end.min(self.width());
        let mut x = col;
        for c in nfc_chars(text) {
            let c = if is_displayed_control(c) { ' ' } else { c };
            let w = char_width(c);
            if w == 0 {
                continue;
            }
            if x.saturating_add(w) > end {
                break;
            }
            self.clear_wide_edge(x, w);
            self.cells[x as usize] = Cell { ch: c, style };
            if w == 2 {
                self.cells[x as usize + 1] = Cell { ch: CONT, style };
            }
            x += w;
        }
        x
    }

    /// Before writing a cell of width `w` at `x`, clears half of an existing
    /// wide character that would become orphaned: if `x` is the continuation
    /// (`CONT`) of a wide character, its start at `x - 1`; if the cell right
    /// after the write (`x + w`) is a continuation, its start was just
    /// overwritten: that continuation.
    fn clear_wide_edge(&mut self, x: u16, w: u16) {
        let i = x as usize;
        let empty = Cell { ch: ' ', style: Style::NORMAL };
        if i > 0 && self.cells[i].ch == CONT {
            self.cells[i - 1] = empty;
        }
        let after = i + w as usize;
        if after < self.cells.len() && self.cells[after].ch == CONT {
            self.cells[after] = empty;
        }
    }

    pub fn zone(&mut self, start: u16, end: u16, target: T) {
        if start < end {
            self.zones.push(Zone { start, end, target });
        }
    }

    /// Records a block, cut to the grid; an empty one (`start >= end` once cut) is not kept. The
    /// blocks stay ordered by their first cell, whichever order they are recorded in.
    pub fn group(&mut self, g: Group) {
        let end = g.end.min(self.width());
        if g.start < end {
            let at = self.groups.partition_point(|b| b.start <= g.start);
            self.groups.insert(at, Group { end, ..g });
        }
    }

    /// Whether the clock's block sits centred, out of the order (`notch`).
    pub fn centred(&self) -> bool {
        self.centred
    }

    pub fn set_centred(&mut self) {
        self.centred = true;
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn split(&self) -> u16 {
        self.split
    }

    pub fn set_split(&mut self, col: u16) {
        self.split = col.min(self.width());
    }

    pub fn target_at(&self, col: u16) -> Option<&T> {
        self.zone_at(col).map(|z| &z.target)
    }

    /// The zone under `col` (its target and cells: the menu popup's anchor).
    pub fn zone_at(&self, col: u16) -> Option<&Zone<T>> {
        self.zones.iter().find(|z| (z.start..z.end).contains(&col))
    }

    /// Text of the grid (snapshots), continuations of wide characters omitted.
    pub fn text(&self) -> String {
        self.cells.iter().filter(|c| c.ch != CONT).map(|c| c.ch).collect()
    }

    /// One style code per cell (see `Style::code`).
    pub fn styles(&self) -> String {
        self.cells.iter().map(|c| c.style.code()).collect()
    }
}

#[cfg(test)]
mod tests;
