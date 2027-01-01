//! The miniature bar in blocks: its bands, its caps and each block drawn in the style chosen.

use crate::look::theme::color;
use crate::ui::draw::put;
use crate::views::appearance::preview::blocks::{
    Block, Run, TITLE, active_span, blocks, fill, fit, left_end, on_hue, pills_apply, right_width,
};
use crate::views::appearance::preview::{frame, on};
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::style::decoration::Decoration;
use alpheus_common::theme::settings::style::shape::Shape as StyleShape;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// Cells a tab leaves free on each side of its band.
const TAB_INSET: u16 = 3;

/// Where a shape puts the content: the cells the blocks are laid out in and the background under
/// the text (None: the tab's own shows through).
struct Area {
    cells: Rect,
    row: Option<Rgb>,
}

/// What one mini bar's blocks are drawn with: where, and how the style decorates them.
struct Mini<'a> {
    p: &'a Roles,
    area: Rect,
    y: u16,
    /// The background under the text (None: the tab's own shows through).
    row: Option<Rgb>,
    shape: StyleShape,
    decoration: Decoration,
    /// Blocks end in half-blocks of their colour rather than in spaces.
    rounded: bool,
    pills: bool,
    underline: bool,
    round: bool,
    powerline: bool,
}

/// One rounded band of `bar_bg` over `r` (a row), its ends half-blocks: the floating look.
fn band(buf: &mut Buffer, r: Rect, y: u16, p: &Roles) {
    put(buf, r, r.x, y, "▐", Style::default().fg(color(p.bar_bg)));
    put(buf, r, r.x + 1, y, &" ".repeat(usize::from(r.width.saturating_sub(2))), on(Style::default(), Some(p.bar_bg)));
    put(buf, r, r.right().saturating_sub(1), y, "▌", Style::default().fg(color(p.bar_bg)));
}

/// The shape part: draws what the shape draws before the blocks and returns where they go.
/// Full: the row is the bar's. Islands: nothing, the blocks are the islands. One band
/// (`floating`'s look, also under the notch): a rounded bar across. Tab: the same, inset.
/// Two bands and wings: nothing yet, `side_bands` draws them once the blocks' extent is known.
fn shape_area(buf: &mut Buffer, inner: Rect, y: u16, p: &Roles, shape: StyleShape) -> Area {
    let inset = |r: Rect, by: u16| Rect::new(r.x + by, r.y, r.width.saturating_sub(2 * by), 1);
    match shape {
        StyleShape::Islands => Area { cells: inner, row: None },
        StyleShape::Full | StyleShape::TwoBands | StyleShape::Wings => Area { cells: inner, row: Some(p.bar_bg) },
        StyleShape::Band | StyleShape::Notch | StyleShape::Tab => {
            let r = if shape == StyleShape::Tab { inset(inner, TAB_INSET) } else { inner };
            band(buf, r, y, p);
            Area { cells: inset(r, 1), row: Some(p.bar_bg) }
        }
    }
}

/// Two bands or wings, first pass: the band's background under each side's blocks, from `spans`
/// (x, width) of the left and the right side.
fn side_bands(buf: &mut Buffer, area: Rect, y: u16, p: &Roles, spans: [Option<(u16, u16)>; 2]) {
    for (x, w) in spans.into_iter().flatten() {
        put(buf, area, x, y, &" ".repeat(usize::from(w)), on(Style::default(), Some(p.bar_bg)));
    }
}

/// Second pass, over the blocks: the ends of those bands, half-blocks. The wings keep their outer
/// ends square, against the frame.
fn side_caps(buf: &mut Buffer, area: Rect, y: u16, p: &Roles, shape: StyleShape, spans: [Option<(u16, u16)>; 2]) {
    let cap = Style::default().fg(color(p.bar_bg));
    for (i, span) in spans.into_iter().enumerate() {
        let Some((x, w)) = span else { continue };
        let square = |outer: bool| shape == StyleShape::Wings && outer;
        if !square(i == 0) {
            put(buf, area, x, y, "▐", cap);
        }
        if !square(i == 1) {
            put(buf, area, x + w.saturating_sub(1), y, "▌", cap);
        }
    }
}

/// `text` split after its first character.
fn split_first(text: &str) -> (&str, &str) {
    match text.char_indices().nth(1) {
        Some((i, _)) => text.split_at(i),
        None => (text, ""),
    }
}

/// The mini bar under a style other than `flat`, approximated in cells, from the style's parts:
/// the shape first, then the decoration; the surface is not shown.
/// - Blocks are cell backgrounds.
/// - Rounded ends are half-blocks in the block's colour.
/// - Powerline arrows are U+E0B0 / U+E0B2.
/// - The underline is `━` on the frame's bottom row.
/// - A shape other than the full row leaves the bar itself transparent, so the tab's background
///   shows there. `ghost` cannot blend in cells: its bar is drawn on `bar_bg`.
/// - Decorations: `│` before a group (rails, dividers), `(` and `)` around it (brackets), `●` for
///   the module's icon (dots), a filled first cell (chips), blocks as islands (capsules, wells).
pub(in crate::views) fn mini_blocks(buf: &mut Buffer, clip: Rect, r: Rect, p: &Roles, colors: ModuleColors, style: BarStyle) {
    let parts = style.parts();
    let shape = parts.shape;
    let bar = if shape == StyleShape::Full { Some(p.bar_bg) } else { None };
    frame(buf, clip, r, on(Style::default().fg(color(p.fg)), bar), on(Style::default().fg(color(p.border_over(p.bar_bg))), bar));
    if r.width < 4 || r.height < 3 {
        return;
    }
    let y = r.y + 1;
    let inner = Rect::new(r.x + 1, y, r.width - 2, 1).intersection(clip);
    let Area { cells: area, row } = shape_area(buf, inner, y, p, shape);
    let powerline = matches!(parts.decoration, Decoration::Arrows | Decoration::RoundCaps);
    let (left, right, clock) = fit_sides(p, colors, shape, area, powerline);
    let fills: Vec<Option<Rgb>> = left.iter().chain(&right).chain(&clock).enumerate().map(|(i, b)| fill(p, style, colors, b, i)).collect();
    let round = parts.decoration == Decoration::RoundCaps;
    let mini = Mini {
        p,
        area,
        y,
        row,
        shape,
        decoration: parts.decoration,
        rounded: !matches!(
            parts.decoration,
            Decoration::Separators | Decoration::Underline | Decoration::Clean | Decoration::Arrows | Decoration::RoundCaps
        ),
        // Pills fills and picks the text under the block styles only; under underline it is `full`,
        // which `blocks` already gives its runs.
        pills: (colors == ModuleColors::Pills && pills_apply(style)) || round,
        // Underline / clean: the active workspace has no fill, its text is accent.
        underline: matches!(parts.decoration, Decoration::Underline | Decoration::Clean),
        round,
        powerline,
    };
    let (left_end, start) = mini.draw(buf, &left, &right, &clock, &fills);
    // Underline: a rule on the frame's bottom row, in accent under the active workspace and, with
    // module colours icons, full or pills, in each hued block's hue under that block.
    // Clean (`scrim` / `veil`): only the accent rule under the active workspace.
    if mini.underline {
        let rule = |buf: &mut Buffer, x: u16, w: u16, c: Rgb| {
            put(buf, clip, x, r.bottom() - 1, &"━".repeat(usize::from(w)), on(Style::default().fg(color(c)), Some(p.bar_bg)));
        };
        if let Some((x, w)) = active_span(&left, area.x) {
            rule(buf, x, w, p.accent);
        }
        if parts.decoration == Decoration::Underline && colors != ModuleColors::None && start > left_end {
            let mut x = start;
            for b in &right {
                if let Some(hue) = b.hue {
                    rule(buf, x, b.width() + 2, hue);
                }
                x += b.width() + 3;
            }
        }
    }
}

/// The mini bar's blocks laid out for `area`: the notch's clock leaves the right side before the
/// sides are fitted, then what would run under it gives way.
fn fit_sides(p: &Roles, colors: ModuleColors, shape: StyleShape, area: Rect, powerline: bool) -> (Vec<Block>, Vec<Block>, Option<Block>) {
    let (mut left, mut right) = blocks(p, colors);
    let clock = if shape == StyleShape::Notch { right.pop() } else { None };
    fit(&mut left, &mut right, area.width, powerline);
    if let Some(c) = &clock {
        // What would run under the clock gives way: the title first, then the right side's modules.
        let w = c.width() + 2;
        let cx = area.x + area.width.saturating_sub(w) / 2;
        if left.len() > TITLE && area.x + left_end(&left, false) + 1 >= cx {
            left.remove(TITLE);
        }
        while !right.is_empty() && area.right().saturating_sub(right_width(&right, false)) <= cx + w {
            right.pop();
        }
    }
    (left, right, clock)
}

impl Mini<'_> {
    /// Draws the sides and the notch's clock; `fills` are the blocks' fills in the order left,
    /// right, clock. Returns where the left side ends and where the right side starts.
    fn draw(&self, buf: &mut Buffer, left: &[Block], right: &[Block], clock: &Option<Block>, fills: &[Option<Rgb>]) -> (u16, u16) {
        let (area, y, powerline) = (self.area, self.y, self.powerline);
        let (lfill, rest) = fills.split_at(left.len());
        let (rfill, cfill) = rest.split_at(right.len());
        // Round caps are half blocks, no Nerd Font glyph: the left half in the block's colour over the
        // next one, a left side's cap bulging right and a right side's left.
        let (lglyph, rglyph) = if self.round { ("▌", "▐") } else { ("\u{e0b0}", "\u{e0b2}") };
        let left_cells = left_end(left, powerline);
        let start = area.right().saturating_sub(right_width(right, powerline));
        let spans = [
            (!left.is_empty()).then_some((area.x, left_cells)),
            (!right.is_empty() && start > area.x + left_cells).then_some((start, area.right() - start)),
        ];
        let side = matches!(self.shape, StyleShape::TwoBands | StyleShape::Wings);
        if side {
            side_bands(buf, area, y, self.p, spans);
        }
        // Left: blocks with one blank cell between them (powerline: an arrow out of each block).
        let mut x = area.x;
        for (i, b) in left.iter().enumerate() {
            x = self.block(buf, x, b, lfill[i]);
            x += if powerline { self.arrow(buf, x, lglyph, lfill[i], lfill.get(i + 1).copied().flatten()) } else { 1 };
        }
        let left_end = if powerline { x } else { x.saturating_sub(1) };
        // Right, right-aligned, only when it fits after the left side.
        if start > left_end {
            let mut x = start;
            for (j, b) in right.iter().enumerate() {
                if powerline {
                    let behind = if j == 0 { None } else { rfill[j - 1] };
                    x += self.arrow(buf, x, rglyph, rfill[j], behind);
                } else if j > 0 {
                    x += 1;
                }
                x = self.block(buf, x, b, rfill[j]);
            }
        }
        if side {
            side_caps(buf, area, y, self.p, self.shape, spans);
        }
        // The notch's clock, in the middle of the band when it clears both sides.
        if let (Some(b), Some(f)) = (clock, cfill.first()) {
            let w = b.width() + 2;
            let cx = area.x + area.width.saturating_sub(w) / 2;
            if cx > left_end && cx + w < start.min(area.right()) {
                self.block(buf, cx, b, *f);
            }
        }
        (left_end, start)
    }

    /// One block: lead cell, runs, trail cell; returns the x after it.
    fn block(&self, buf: &mut Buffer, x: u16, b: &Block, f: Option<Rgb>) -> u16 {
        let (p, row) = (self.p, self.row);
        let end = |glyph: &'static str| match (self.rounded, f) {
            (true, Some(f)) => (glyph, on(Style::default().fg(color(f)), row)),
            _ => (" ", on(Style::default(), f.or(row))),
        };
        // The decoration's own lead and trail cells, in the border colour.
        let mark = |glyph: &'static str| (glyph, on(Style::default().fg(color(p.border_over(p.bar_bg))), f.or(row)));
        let (lead, trail) = match self.decoration {
            Decoration::Rails | Decoration::Dividers => (mark("│"), end("▌")),
            Decoration::Brackets => (mark("("), mark(")")),
            _ => (end("▐"), end("▌")),
        };
        let mut cx = x;
        cx += put(buf, self.area, cx, self.y, lead.0, lead.1);
        for (k, run) in b.runs.iter().enumerate() {
            cx = self.run(buf, cx, b, k, run, f);
        }
        cx + put(buf, self.area, cx, self.y, trail.0, trail.1)
    }

    /// The `k`th run of block `b`, at `cx`; returns the x after it.
    fn run(&self, buf: &mut Buffer, mut cx: u16, b: &Block, k: usize, run: &Run, f: Option<Rgb>) -> u16 {
        let p = self.p;
        let (fg, bg) = if self.underline && run.bg.is_some() { (p.accent, None) } else { (run.fg, run.bg) };
        // A visible workspace, as the bar paints it: `raised` on a `pill_bg` block.
        let bg = if run.visible { Some(if f == Some(p.pill_bg) { p.raised } else { p.pill_bg }) } else { bg };
        let ink = match f {
            Some(f) if self.pills && b.hue.is_some() && !run.state && bg.is_none() => on_hue(p, f),
            _ => fg,
        };
        let base = on(Style::default().fg(color(ink)), bg.or(f).or(self.row));
        let (mut text, mut head) = (run.text, None);
        if k == 0 && b.hue.is_some() {
            // The module's icon: a dot under dots, a filled cell under chips.
            let (icon, rest) = split_first(run.text);
            match self.decoration {
                Decoration::Dots => (head, text) = (Some(("●", base)), rest),
                Decoration::Chips => (head, text) = (Some((icon, base.bg(color(p.pill_bg)))), rest),
                _ => {}
            }
        }
        if let Some((glyph, style)) = head {
            cx += put(buf, self.area, cx, self.y, glyph, style);
        }
        cx + put(buf, self.area, cx, self.y, text, base)
    }

    /// A powerline arrow or round cap at `x`, from one block's fill into the next.
    fn arrow(&self, buf: &mut Buffer, x: u16, glyph: &str, from: Option<Rgb>, into: Option<Rgb>) -> u16 {
        put(buf, self.area, x, self.y, glyph, on(Style::default().fg(color(from.unwrap_or(self.p.bar_bg))), into.or(self.row)))
    }
}
