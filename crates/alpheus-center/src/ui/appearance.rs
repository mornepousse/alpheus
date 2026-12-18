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
use alpheus_common::theme::Mode;
use alpheus_common::theme::settings::{BarStyle, Family, ModeSetting, ModuleColors};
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

mod preview;

use preview::{mini_bar, mini_blocks, mini_menu};

#[cfg(test)]
mod tests;
