//! `Block`, one module of the miniature bar, and the runs of text it is made of.

use alpheus_common::theme::contrast::ratio;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::style::decoration::Decoration;
use alpheus_common::theme::settings::style::shape::Shape as StyleShape;

/// The title's index in the left side (after the workspaces).
pub(in crate::views) const TITLE: usize = 1;
/// The shortest title worth showing; shorter, it is dropped.
pub(in crate::views) const TITLE_MIN: usize = 3;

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
    pub(super) fn width(&self) -> u16 {
        self.runs.iter().map(|r| r.text.chars().count() as u16).sum()
    }
}

/// The mini bar's blocks, left then right: the flat line's content, grouped as workspaces, title |
/// status (sound, network, battery), resources (memory), clock.
pub(super) fn blocks(p: &Roles, colors: ModuleColors) -> (Vec<Block>, Vec<Block>) {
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
pub(super) fn on_hue(p: &Roles, hue: Rgb) -> Rgb {
    if ratio(p.bar_bg, hue) >= ratio(p.fg, hue) { p.bar_bg } else { p.fg }
}

/// Whether `module_colors = "pills"` does anything under `style`: the daemon's table
/// (`paint::styles::blocks::pills`), the styles that draw a block per group and floating.
pub(super) fn pills_apply(style: BarStyle) -> bool {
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
pub(super) fn fill(p: &Roles, style: BarStyle, colors: ModuleColors, b: &Block, i: usize) -> Option<Rgb> {
    let parts = style.parts();
    let pills = colors == ModuleColors::Pills && pills_apply(style);
    let pill = if pills { Some(b.hue.unwrap_or(p.pill_bg)) } else { None };
    match (parts.decoration, parts.surface) {
        (Decoration::Separators, _) => None,
        (Decoration::Underline, _) => Some(p.pill_bg),
        // Always in its hue, whatever the module colours; without one, the alternating tones.
        (Decoration::RoundCaps, _) => Some(b.hue.unwrap_or_else(|| if i.is_multiple_of(2) { p.pill_bg } else { p.raised })),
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

/// Cells the left side takes up to its last cell (powerline: its last arrow included).
pub(super) fn left_end(left: &[Block], powerline: bool) -> u16 {
    let w: u16 = left.iter().map(|b| b.width() + 3).sum();
    if powerline { w } else { w.saturating_sub(1) }
}

/// Cells the right side takes: blocks with a gap between them (powerline: an arrow before each).
pub(super) fn right_width(right: &[Block], powerline: bool) -> u16 {
    let w: u16 = right.iter().map(|b| b.width() + 3).sum();
    if powerline { w } else { w.saturating_sub(1) }
}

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
