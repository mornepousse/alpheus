//! The Theme tab's drawing: the theme list on the left, the preview of the theme under the cursor on
//! the right, and the mode, module-colours and style rows below.
//!
//! The preview is a mini bar in the chosen style and a mini menu, drawn in cells with the previewed
//! theme's own roles: `mini_bar` for the flat line, `mini_blocks` for the other five styles (the
//! blocks are cell backgrounds and the rounded ends half-blocks; the powerline arrows are U+E0B0 and
//! U+E0B2 and the underline is `━`), `mini_menu` for the menu. `tabs::render` calls `render` for this tab, and
//! `hints` gives the keys of the shortcut bar (the keycaps row in the rail).
//!
//! Never:
//! - change the state or read a file: everything here reads the `App` (the roles to preview are
//!   already resolved in `AppearanceTab::preview`);
//! - draw outside `body`: every `put` is clipped to it, and a region that is clickable is clipped
//!   to it too.
//!
//! See: docs/features/themes.md, docs/features/control-center.md.

use super::draw::{put, truncate};
use super::hit::{HitMap, Target};
use crate::app::App;
use crate::app::action::Action;
use crate::app::appearance::{Focus, STYLES, colors_label, mode_label, style_label};
use crate::app::keymap::Keymap;
use crate::theme::color;
use alpheus_common::theme::contrast::ratio;
use alpheus_common::theme::settings::{BarStyle, Decoration, Family, ModeSetting, ModuleColors, Shape as StyleShape};
use alpheus_common::theme::{Mode, Rgb, Roles};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// The keys the shortcut bar (the keycaps row in the rail) offers on this tab: choose in the list or along the focused row, apply.
pub(super) fn hints(pairs: &mut Vec<(String, &'static str)>, app: &App, km: &Keymap) {
    if app.appearance.focus != Focus::List {
        pairs.push((format!("{}/{}", km.label(Action::Left), km.label(Action::Right)), "Choose"));
    } else {
        pairs.push((format!("{}/{}", km.label(Action::Up), km.label(Action::Down)), "Choose"));
    }
    pairs.push((km.label(Action::Activate), "Apply"));
}

/// Width of the list column, and the gap before the preview.
const LIST_W: u16 = 30;
const GAP: u16 = 2;
/// The preview's frames: widest, and narrowest worth drawing.
const PREVIEW_W: u16 = 46;
const PREVIEW_MIN: u16 = 22;
/// The preview's frame under a style other than `flat`: the blocks need more room than the flat line.
const PREVIEW_BLOCKS_W: u16 = 54;
/// Column of the chips of the mode, module-colours and style rows, from the body's left edge.
const CHIPS_X: u16 = 16;
/// Column of a family's name on its first chip line, from the body's left edge.
const FAMILY_X: u16 = 7;
/// Column of the "dark only" tags in a list row.
const TAG_X: u16 = 18;
/// Inner width of the mini menu.
const MENU_W: u16 = 12;

/// Draws the tab in `body`: the list (scrolled to keep the cursor in view), the three chip rows, and
/// the preview beside the list when there is room for it. Each theme, chip and style adds its
/// clickable region to `hits`.
pub fn render(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap) {
    let th = &app.theme;
    let ap = &app.appearance;
    // The mode row sits under the list when it fits, else on the body's last row with the list
    // scrolled so the cursor stays visible. Nothing is drawn or made clickable outside `body`.
    let n = ap.entries.len();
    // A blank row sits between the list and the three chip rows when everything fits with it.
    // The style chips take as many lines as their three families need at this width.
    let (style_chips, style_lines, firsts) = style_layout(body.width.saturating_sub(CHIPS_X));
    let chip_rows = 2 + usize::from(style_lines);
    // The "Theme" caption goes when its row is the one that keeps the whole list on screen (the
    // rail's header already names the tab).
    let head = usize::from(usize::from(body.height) >= n + 1 + chip_rows || usize::from(body.height) < n + chip_rows);
    if head == 1 {
        put(buf, body, body.x, body.y, "Theme", Style::default().fg(th.muted).add_modifier(Modifier::BOLD));
    }
    let gap = usize::from(usize::from(body.height) >= n + head + 1 + chip_rows);
    // The cursor's row always shows: on the tiniest bodies the last chip rows are clipped instead.
    let room = usize::from(body.height).saturating_sub(head + chip_rows + gap).max(1);
    let shown = n.min(room);
    let offset = if ap.cursor >= shown { ap.cursor + 1 - shown } else { 0 };
    let mode_y = body.y + (head + shown + gap) as u16;
    theme_list(buf, body, app, hits, (head, offset, shown));
    chip_rows_at(buf, body, app, hits, mode_y, (&style_chips, firsts));
    preview(buf, body, app, mode_y);
}

/// The theme list: `shown` rows from `offset`, the first on the body's row `head`.
fn theme_list(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, (head, offset, shown): (usize, usize, usize)) {
    let th = &app.theme;
    let ap = &app.appearance;
    for (i, e) in ap.entries.iter().enumerate().skip(offset).take(shown) {
        let y = body.y + (head + i - offset) as u16;
        let row = Rect::new(body.x, y, LIST_W.min(body.width), 1);
        let on_cursor = i == ap.cursor;
        let base = if on_cursor { th.selected() } else { Style::default().fg(th.fg) };
        if on_cursor {
            put(buf, row, row.x, y, &" ".repeat(usize::from(row.width)), base);
        }
        put(buf, row, row.x, y, if on_cursor { "❯" } else { " " }, Style::default().fg(th.accent).bg(base.bg.unwrap_or(th.bg)));
        if ap.applied == Some(i) {
            put(buf, row, row.x + 2, y, "●", Style::default().fg(th.accent).bg(base.bg.unwrap_or(th.bg)));
        }
        put(buf, row, row.x + 4, y, &truncate(e.label, 20), base);
        if e.dark_only {
            // A column of its own, clear of the longest preset name.
            put(buf, row, row.x + TAG_X, y, "dark only", Style::default().fg(th.muted).bg(base.bg.unwrap_or(th.bg)));
        }
        hits.push(row.intersection(body), Target::AppearanceTheme(i));
    }
}

/// A chip's look: plain when it is not the chosen one, filled when its row has the focus.
fn chip_style(selected: bool, focused: bool, th: &crate::theme::Theme) -> Style {
    if !selected {
        Style::default().fg(th.muted)
    } else if focused {
        th.filled()
    } else {
        th.selected()
    }
}

/// The three chip rows from `mode_y`: mode, module colours, then the style chips, in `(chips, firsts)`
/// as `style_layout` placed them.
fn chip_rows_at(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, mode_y: u16, (style_chips, firsts): (&[StyleChip], [u16; 3])) {
    let th = &app.theme;
    let ap = &app.appearance;
    put(buf, body, body.x, mode_y, "Mode", Style::default().fg(th.muted).add_modifier(Modifier::BOLD));
    let mut x = body.x + CHIPS_X;
    for m in ModeSetting::ALL {
        let w = put(buf, body, x, mode_y, &format!(" {} ", mode_label(m)), chip_style(m == ap.mode, ap.focus == Focus::Mode, th));
        hits.push(Rect::new(x, mode_y, w, 1).intersection(body), Target::AppearanceMode(m));
        x = x.saturating_add(w + 1);
    }
    let colors_y = mode_y + 1;
    put(buf, body, body.x, colors_y, "Module colours", Style::default().fg(th.muted).add_modifier(Modifier::BOLD));
    let mut x = body.x + CHIPS_X;
    for m in ModuleColors::ALL {
        let w = put(
            buf,
            body,
            x,
            colors_y,
            &format!(" {} ", colors_label(m)),
            chip_style(m == ap.module_colors, ap.focus == Focus::Colors, th),
        );
        hits.push(Rect::new(x, colors_y, w, 1).intersection(body), Target::AppearanceColors(m));
        x = x.saturating_add(w + 1);
    }
    let style_y = colors_y + 1;
    put(buf, body, body.x, style_y, "Style", Style::default().fg(th.muted).add_modifier(Modifier::BOLD));
    // Three lines of chips, one per family, each wrapping at the body's width.
    for (family, line) in FAMILIES.iter().zip(firsts) {
        put(buf, body, body.x + FAMILY_X, style_y + line, family_name(*family), Style::default().fg(th.muted));
    }
    for c in style_chips {
        let (x, y) = (body.x + CHIPS_X + c.dx, style_y + c.line);
        let w = style_label(c.style).len() as u16 + 2;
        put(buf, body, x, y, &format!(" {} ", style_label(c.style)), chip_style(c.style == ap.style, ap.focus == Focus::Style, th));
        hits.push(Rect::new(x, y, w, 1).intersection(body), Target::AppearanceStyle(c.style));
    }
}

/// The preview beside the list, when there is a preset under the cursor and room for it.
fn preview(buf: &mut Buffer, body: Rect, app: &App, mode_y: u16) {
    let th = &app.theme;
    let ap = &app.appearance;
    let (Some(roles), Some(entry)) = (&ap.preview, ap.cursor_entry()) else { return };
    // The chip rows reach into the preview's column: on short bodies the preview stops above
    // them, so a chip's region always shows that chip.
    let body = Rect { height: mode_y.saturating_sub(body.y).min(body.height), ..body };
    let px = body.x + LIST_W + GAP;
    let avail = body.right().saturating_sub(px);
    if avail < PREVIEW_MIN {
        return;
    }
    // What is drawn: a preset with no light variant shows its dark half.
    let mode = if ap.effective_mode() == Mode::Light && !entry.dark_only { "light" } else { "dark" };
    put(buf, body, px, body.y, &format!("Preview — {}, {mode}", entry.label), Style::default().fg(th.muted).add_modifier(Modifier::BOLD));
    if ap.style == BarStyle::Flat {
        mini_bar(buf, body, Rect::new(px, body.y + 1, avail.min(PREVIEW_W), 3), roles, ap.module_colors);
    } else {
        mini_blocks(buf, body, Rect::new(px, body.y + 1, avail.min(PREVIEW_BLOCKS_W), 3), roles, ap.module_colors, ap.style);
    }
    let w = avail.min(PREVIEW_W);
    mini_menu(buf, body, Rect::new(px, body.y + 5, (MENU_W + 2).min(w), 5), roles);
    if let Some(note) = &ap.preview_note {
        put(buf, body, px, body.y + 10, &truncate(note, usize::from(avail)), Style::default().fg(th.error));
    }
}

/// The families, in the Theme tab's order.
const FAMILIES: [Family; 3] = [Family::Plain, Family::Band, Family::Split];

fn family_name(f: Family) -> &'static str {
    match f {
        Family::Plain => "Plain",
        Family::Band => "Band",
        Family::Split => "Split",
    }
}

/// One style chip's place: its offset from the chips' column and its line under the "Style" row.
struct StyleChip {
    style: BarStyle,
    dx: u16,
    line: u16,
}

/// The style chips of each family, a family per line at least, wrapping within `width` cells with
/// a one-cell gap. Returns the chips, the number of lines they take and the first line of each
/// family.
fn style_layout(width: u16) -> (Vec<StyleChip>, u16, [u16; 3]) {
    let mut chips = Vec::with_capacity(STYLES.len());
    let (mut line, mut firsts) = (0, [0; 3]);
    for (i, family) in FAMILIES.iter().enumerate() {
        firsts[i] = line;
        let mut dx = 0;
        for style in STYLES.iter().filter(|s| s.family() == *family) {
            let w = style_label(*style).len() as u16 + 2;
            if dx > 0 && dx + w > width {
                (dx, line) = (0, line + 1);
            }
            chips.push(StyleChip { style: *style, dx, line });
            dx += w + 1;
        }
        line += 1;
    }
    (chips, line, firsts)
}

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
fn mini_bar(buf: &mut Buffer, clip: Rect, r: Rect, p: &Roles, colors: ModuleColors) {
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
struct Run {
    text: &'static str,
    fg: Rgb,
    bg: Option<Rgb>,
    state: bool,
    visible: bool,
}

/// A block of the mini bar, as the real bar groups its modules, and the hue
/// `pills` fills it with (its first module's).
struct Block {
    runs: Vec<Run>,
    hue: Option<Rgb>,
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
/// (`painter::blocks::pills`), the styles that draw a block per group and floating.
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
const TITLE: usize = 1;
/// The shortest title worth showing; shorter, it is dropped.
const TITLE_MIN: usize = 3;

/// Makes both sides fit `width` cells with a blank between them. What gives way, in order: the
/// title is shortened, then dropped; then the clock; then the modules. The workspaces stay.
fn fit(left: &mut Vec<Block>, right: &mut Vec<Block>, width: u16, powerline: bool) {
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
fn mini_blocks(buf: &mut Buffer, clip: Rect, r: Rect, p: &Roles, colors: ModuleColors, style: BarStyle) {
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
fn active_span(left: &[Block], x: u16) -> Option<(u16, u16)> {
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
fn mini_menu(buf: &mut Buffer, clip: Rect, r: Rect, p: &Roles) {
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

#[cfg(test)]
mod tests;
