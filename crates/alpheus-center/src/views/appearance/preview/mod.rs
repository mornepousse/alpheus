//! The Appearance tab's preview, drawn in cells: the mini bar of the previewed theme in the chosen
//! style (`mini_bar` for the flat line, `mini_blocks` for the other five styles) and the mini menu.
//! Moved out of `appearance.rs` so that file has room for the tab's own rows.
//!
//! Never:
//! - change the state or read a file: everything here reads the roles it is given;
//! - draw outside `clip`: every `put` is clipped to it.
//!
//! See: docs/features/themes.md.

use crate::look::theme::color;
use crate::ui::draw::put;
use alpheus_common::theme::contrast::ratio;
use alpheus_common::theme::settings::{BarStyle, Decoration, ModuleColors, Shape as StyleShape};
use alpheus_common::theme::{Rgb, Roles};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// A frame of `r` in `border` over `bg`, the inside filled with `bg`.
fn frame(buf: &mut Buffer, clip: Rect, r: Rect, bg: Style, border: Style) {
    if r.width < 2 || r.height < 2 {
        return;
    }
    let inner = r.width - 2;
    let line = |l: &str, m: &str, rt: &str| format!("{l}{}{rt}", m.repeat(usize::from(inner)));
    put(buf, clip, r.x, r.y, &line("┌", "─", "┐"), border);
    for y in r.y + 1..r.bottom() - 1 {
        put(buf, clip, r.x, y, &line("│", " ", "│"), border);
        put(buf, clip, r.x + 1, y, &" ".repeat(usize::from(inner)), bg);
    }
    put(buf, clip, r.x, r.bottom() - 1, &line("└", "─", "┘"), border);
}

/// The bar of the previewed theme: workspaces (one visible on another output), a title, four modules (sound, network, battery,
/// memory) tinted by `colors` with the theme's hues, and a clock. The battery is low, so it shows
/// the warn colour whatever the setting (a state wins over its hue).
pub(in crate::views) fn mini_bar(buf: &mut Buffer, clip: Rect, r: Rect, p: &Roles, colors: ModuleColors) {
    let bg = Style::default().fg(color(p.fg)).bg(color(p.bar_bg));
    let border = Style::default().fg(color(p.border_over(p.bar_bg))).bg(color(p.bar_bg));
    frame(buf, clip, r, bg, border);
    let (x, y) = (r.x + 1, r.y + 1);
    let inner = Rect::new(x, y, r.width.saturating_sub(2), 1).intersection(clip);
    let on = |c| bg.fg(color(c));
    let mut cx = x;
    cx += put(buf, inner, cx, y, " 1 ", Style::default().fg(color(p.on_accent)).bg(color(p.accent_container)).add_modifier(Modifier::BOLD));
    // Visible on another output: the daemon's `Style::SURFACE`, fg on pill_bg.
    cx += put(buf, inner, cx, y, " 2 ", bg.bg(color(p.pill_bg)));
    cx += put(buf, inner, cx, y, " 3!", on(p.urgent));
    put(buf, inner, cx + 1, y, "notes.md", bg);
    // Right-aligned, only when it fits after the title.
    let modules = MODULES_W + 1 + CLOCK_W;
    let tx = inner.right().saturating_sub(modules + 1);
    if tx > cx + 9 {
        let icon = |hue: Rgb| if colors == ModuleColors::None { bg } else { on(hue) };
        // Pills under flat is full.
        let text = |hue: Rgb| if matches!(colors, ModuleColors::Full | ModuleColors::Pills) { on(hue) } else { bg };
        let h = &p.hues;
        let mut mx = tx;
        mx += put(buf, inner, mx, y, "♪", icon(h.blue));
        mx += put(buf, inner, mx, y, " 84% ", text(h.blue));
        mx += put(buf, inner, mx, y, "≈ ", icon(h.cyan));
        mx += put(buf, inner, mx, y, "▮", on(p.warn));
        mx += put(buf, inner, mx, y, " 15% ", on(p.warn));
        mx += put(buf, inner, mx, y, "▤", icon(h.yellow));
        put(buf, inner, mx, y, " 6G", text(h.yellow));
        put(buf, inner, tx + MODULES_W + 1, y, "14:05", on(p.accent));
    }
}

/// Cells of the mini bar's four modules ("♪ 84% ≈ ▮ 15% ▤ 6G") and of its clock.
const MODULES_W: u16 = 18;
const CLOCK_W: u16 = 5;

/// A run of the mini bar under a block style: its text (one cell per char), its colour, its own
/// background (the active workspace), whether its colour is a state (warn, urgent), which wins
/// over `pills`' contrast-picked text, and whether it is a workspace visible on another output
/// (the bar's `Tint::Pill`: `pill_bg`, or `raised` on a `pill_bg` block).
#[derive(Clone, Copy)]
pub(in crate::views) struct Run {
    pub(in crate::views) text: &'static str,
    pub(in crate::views) fg: Rgb,
    pub(in crate::views) bg: Option<Rgb>,
    pub(in crate::views) state: bool,
    pub(in crate::views) visible: bool,
}

/// A block of the mini bar, as the real bar groups its modules, and the hue
/// `pills` fills it with (its first module's).
pub(in crate::views) struct Block {
    pub(in crate::views) runs: Vec<Run>,
    pub(in crate::views) hue: Option<Rgb>,
}

impl Block {
    fn width(&self) -> u16 {
        self.runs.iter().map(|r| r.text.chars().count() as u16).sum()
    }
}

/// The mini bar's blocks, left then right: the flat line's content, grouped as workspaces, title |
/// status (sound, network, battery), resources (memory), clock.
fn blocks(p: &Roles, colors: ModuleColors) -> (Vec<Block>, Vec<Block>) {
    let run = |text, fg| Run { text, fg, bg: None, state: false, visible: false };
    let state = |text, fg| Run { text, fg, bg: None, state: true, visible: false };
    let icon = |hue| if colors == ModuleColors::None { p.fg } else { hue };
    let text = |hue| if matches!(colors, ModuleColors::Full | ModuleColors::Pills) { hue } else { p.fg };
    let h = &p.hues;
    let active = Run { text: "1", fg: p.on_accent, bg: Some(p.accent_container), state: false, visible: false };
    let visible = Run { visible: true, ..run("2", p.fg) };
    let left = vec![
        Block { runs: vec![active, run(" ", p.fg), visible, run(" ", p.fg), state("3!", p.urgent)], hue: None },
        Block { runs: vec![run("notes.md", p.fg)], hue: None },
    ];
    let right = vec![
        Block {
            runs: vec![
                run("♪", icon(h.blue)),
                run(" 84% ", text(h.blue)),
                run("≈ ", icon(h.cyan)),
                state("▮", p.warn),
                state(" 15%", p.warn),
            ],
            hue: Some(h.blue),
        },
        Block { runs: vec![run("▤", icon(h.yellow)), run(" 6G", text(h.yellow))], hue: Some(h.yellow) },
        Block { runs: vec![run("14:05", p.accent)], hue: None },
    ];
    (left, right)
}

/// Text on a `pills` block: whichever of `bar_bg` and `fg` contrasts more with the hue (a tie: bar_bg).
fn on_hue(p: &Roles, hue: Rgb) -> Rgb {
    if ratio(p.bar_bg, hue) >= ratio(p.fg, hue) { p.bar_bg } else { p.fg }
}

/// Whether `module_colors = "pills"` does anything under `style`: the daemon's table
/// (`paint::styles::blocks::pills`), the styles that draw a block per group and floating.
fn pills_apply(style: BarStyle) -> bool {
    let parts = style.parts();
    matches!(parts.shape, StyleShape::Islands | StyleShape::TwoBands)
        || matches!(
            parts.decoration,
            Decoration::Capsules | Decoration::Wells | Decoration::Chips | Decoration::Brackets | Decoration::Arrows
        )
        || style == BarStyle::Floating
}

/// A block's background under `style`; None where the bar's own background shows. `i` is the
/// block's index over the blocks shown on both sides (0: the workspaces), for powerline's
/// alternation: as the daemon's, `pill_bg` at an even distance from the workspaces, `raised` at an
/// odd one, so the workspaces are on `pill_bg` and neighbours differ.
fn fill(p: &Roles, style: BarStyle, colors: ModuleColors, b: &Block, i: usize) -> Option<Rgb> {
    let parts = style.parts();
    let pills = colors == ModuleColors::Pills && pills_apply(style);
    let pill = if pills { Some(b.hue.unwrap_or(p.pill_bg)) } else { None };
    match (parts.decoration, parts.surface) {
        (Decoration::Separators, _) => None,
        (Decoration::Underline, _) => Some(p.pill_bg),
        // Always in its hue, whatever the module colours; without one, the alternating tones.
        (Decoration::RoundCaps, _) => Some(b.hue.unwrap_or(if i.is_multiple_of(2) { p.pill_bg } else { p.raised })),
        (Decoration::Arrows, _) => match (colors, b.hue) {
            (ModuleColors::Pills, Some(hue)) => Some(hue),
            _ if i.is_multiple_of(2) => Some(p.pill_bg),
            _ => Some(p.raised),
        },
        (Decoration::Blocks | Decoration::Capsules | Decoration::Wells, _) => Some(pill.unwrap_or(p.pill_bg)),
        // One band; under pills only the hued blocks are drawn inside it, as the daemon draws it.
        _ if pills => b.hue,
        _ => None,
    }
}

/// `style` with `c` as its background when there is one: None leaves the cell's own background
/// (the tab's), which is how the preview shows a transparent bar.
fn on(style: Style, c: Option<Rgb>) -> Style {
    match c {
        Some(c) => style.bg(color(c)),
        None => style,
    }
}

/// Cells the left side takes up to its last cell (powerline: its last arrow included).
fn left_end(left: &[Block], powerline: bool) -> u16 {
    let w: u16 = left.iter().map(|b| b.width() + 3).sum();
    if powerline { w } else { w.saturating_sub(1) }
}

/// Cells the right side takes: blocks with a gap between them (powerline: an arrow before each).
fn right_width(right: &[Block], powerline: bool) -> u16 {
    let w: u16 = right.iter().map(|b| b.width() + 3).sum();
    if powerline { w } else { w.saturating_sub(1) }
}

/// The title's index in the left side (after the workspaces).
pub(in crate::views) const TITLE: usize = 1;
/// The shortest title worth showing; shorter, it is dropped.
pub(in crate::views) const TITLE_MIN: usize = 3;

/// Makes both sides fit `width` cells with a blank between them. What gives way, in order: the
/// title is shortened, then dropped; then the clock; then the modules. The workspaces stay.
pub(in crate::views) fn fit(left: &mut Vec<Block>, right: &mut Vec<Block>, width: u16, powerline: bool) {
    let fits = |left: &[Block], right: &[Block]| {
        right.is_empty() || width.saturating_sub(right_width(right, powerline)) > left_end(left, powerline)
    };
    if fits(left, right) {
        return;
    }
    let title = match left.get(TITLE) {
        Some(block) => block.runs.first().map(|run| run.text),
        None => None,
    };
    if let Some(full) = title {
        // Cut at character boundaries (a block's width counts characters): never inside one.
        let cuts: Vec<usize> = full.char_indices().map(|(i, _)| i).skip(TITLE_MIN).collect();
        for &k in cuts.iter().rev() {
            left[TITLE].runs[0].text = &full[..k];
            if fits(left, right) {
                return;
            }
        }
        left.remove(TITLE);
    }
    if !fits(left, right) {
        right.pop();
    }
    if !fits(left, right) {
        right.clear();
    }
}

/// Cells a tab leaves free on each side of its band.
const TAB_INSET: u16 = 3;

/// Where a shape puts the content: the cells the blocks are laid out in and the background under
/// the text (None: the tab's own shows through).
struct Area {
    cells: Rect,
    row: Option<Rgb>,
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
        rounded: !matches!(parts.decoration, Decoration::Separators | Decoration::Underline | Decoration::Arrows | Decoration::RoundCaps),
        // Pills fills and picks the text under the block styles only; under underline it is `full`,
        // which `blocks` already gives its runs.
        pills: (colors == ModuleColors::Pills && pills_apply(style)) || round,
        // Underline: the active workspace has no fill, its text is accent.
        underline: parts.decoration == Decoration::Underline,
        round,
        powerline,
    };
    let (left_end, start) = mini.draw(buf, &left, &right, &clock, &fills);
    // Underline: a rule on the frame's bottom row, in accent under the active workspace and, with
    // module colours icons, full or pills, in each hued block's hue under that block.
    if mini.underline {
        let rule = |buf: &mut Buffer, x: u16, w: u16, c: Rgb| {
            put(buf, clip, x, r.bottom() - 1, &"━".repeat(usize::from(w)), on(Style::default().fg(color(c)), Some(p.bar_bg)));
        };
        if let Some((x, w)) = active_span(&left, area.x) {
            rule(buf, x, w, p.accent);
        }
        if colors != ModuleColors::None && start > left_end {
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

/// The active workspace's run (the one with its own background) in the left side laid out from
/// `x` (each block: a lead cell, its runs, a trail cell, then one cell of gap or arrow): its x and
/// width; None without one.
pub(in crate::views) fn active_span(left: &[Block], x: u16) -> Option<(u16, u16)> {
    let mut bx = x;
    for b in left {
        let mut cx = bx + 1;
        for r in &b.runs {
            let w = r.text.chars().count() as u16;
            if r.bg.is_some() {
                return Some((cx, w));
            }
            cx += w;
        }
        bx += b.width() + 3;
    }
    None
}

/// The menu of the previewed theme: a selected row, a checked row and a plain one.
pub(in crate::views) fn mini_menu(buf: &mut Buffer, clip: Rect, r: Rect, p: &Roles) {
    let bg = Style::default().fg(color(p.fg)).bg(color(p.popup_bg));
    let border = Style::default().fg(color(p.border_over(p.popup_bg))).bg(color(p.popup_bg));
    frame(buf, clip, r, bg, border);
    let x = r.x + 1;
    let inner_w = usize::from(r.width.saturating_sub(2));
    let sel = Style::default().fg(color(p.fg)).bg(color(p.selection));
    put(buf, clip, x, r.y + 1, &format!(" {:<w$}", "Open", w = inner_w.saturating_sub(1)), sel);
    put(buf, clip, x + 1, r.y + 2, "✓", bg.fg(color(p.accent2)));
    put(buf, clip, x + 3, r.y + 2, "Mute", bg);
    put(buf, clip, x + 3, r.y + 3, "Low", bg);
}
