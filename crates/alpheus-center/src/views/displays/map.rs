//! The map of the enabled screens, scaled into a grid of cells.

use crate::app::center::App;
use crate::ui::draw::{put, truncate};
use alpheus_ipc::displays::geometry::logical_size;
use alpheus_ipc::displays::output::{Output, short_names};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// Maximum map height, in rows.
pub const MAP_ROWS: u16 = 8;

/// A map cell: character, and does it belong to the focused screen?
pub type MapCell = Option<(char, bool)>;

/// How the screens' layout maps to cells: its top left corner, the cells per pixel on each axis and
/// the grid's size.
struct MapScale {
    min_x: i32,
    min_y: i32,
    kx: f64,
    ky: f64,
    cols: usize,
    rows: usize,
}

/// Scaled map of the enabled screens, at most `width` columns. One terminal
/// row is worth roughly two columns. Each screen carries its number (rank
/// in the list) and its short name; the one focused in the list carries "●".
pub fn map_canvas(outs: &[Output], focused: Option<&str>, width: u16) -> Vec<Vec<MapCell>> {
    let labels = short_names(outs);
    let boxes: Vec<(usize, i32, i32, i32, i32)> = outs
        .iter()
        .enumerate()
        .filter_map(|(i, o)| {
            o.active.as_ref().map(|a| {
                let (w, h) = logical_size(a.mode, a.scale, a.transform);
                (i, a.x, a.y, w, h)
            })
        })
        .collect();
    if boxes.is_empty() || width < 4 {
        return Vec::new();
    }
    let scale = MapScale::new(&boxes, width);
    let mut grid: Vec<Vec<MapCell>> = vec![vec![None; scale.cols]; scale.rows];
    for (i, x, y, w, h) in boxes {
        let foc = focused == Some(outs[i].name.as_str());
        draw_screen(&mut grid, &scale, (x, y, w, h), &labels[i], i + 1, foc);
    }
    grid
}

impl MapScale {
    /// The scale that fits the `boxes` (index, x, y, width, height) in `width` columns and `MAP_ROWS` rows.
    fn new(boxes: &[(usize, i32, i32, i32, i32)], width: u16) -> MapScale {
        let min_x = boxes.iter().map(|b| b.1).min().unwrap_or(0);
        let min_y = boxes.iter().map(|b| b.2).min().unwrap_or(0);
        let max_x = boxes.iter().map(|b| b.1 + b.3).max().unwrap_or(1);
        let max_y = boxes.iter().map(|b| b.2 + b.4).max().unwrap_or(1);
        let (bw, bh) = (f64::from((max_x - min_x).max(1)), f64::from((max_y - min_y).max(1)));
        let ky = (f64::from(MAP_ROWS) / bh).min(f64::from(width) / bw / 2.0);
        let kx = ky * 2.0;
        let cols = ((bw * kx).round() as usize).clamp(1, usize::from(width));
        let rows = ((bh * ky).round() as usize).clamp(1, usize::from(MAP_ROWS));
        MapScale { min_x, min_y, kx, ky, cols, rows }
    }
}

/// One screen in the grid, at `(x, y, w, h)` of the layout: a frame with its name, its number and
/// the focus mark, or the one-line form when it is too small for a frame.
fn draw_screen(grid: &mut [Vec<MapCell>], sc: &MapScale, (x, y, w, h): (i32, i32, i32, i32), label: &str, num: usize, foc: bool) {
    let (cols, rows) = (sc.cols, sc.rows);
    let cx = |v: i32| ((f64::from(v - sc.min_x) * sc.kx).round() as usize).min(cols);
    let cy = |v: i32| ((f64::from(v - sc.min_y) * sc.ky).round() as usize).min(rows);
    let (x0, y0) = (cx(x).min(cols - 1), cy(y).min(rows - 1));
    let x1 = cx(x + w).max(x0 + 1);
    let y1 = cy(y + h).max(y0 + 1);
    let mut set = |c: usize, r: usize, ch: char| {
        if r < rows && c < cols {
            grid[r][c] = Some((ch, foc));
        }
    };
    let number = num.to_string();
    let (wc, hc) = (x1 - x0, y1 - y0);
    if hc == 1 || wc < 3 {
        // Too small for a frame: "[Alpha 3]" on one line.
        let text = truncate(&format!("[{label} {number}]"), wc);
        for (k, ch) in text.chars().enumerate() {
            set(x0 + k, y0, ch);
        }
        return;
    }
    let (r0, r1) = (y0, y1 - 1);
    for c in x0..x1 {
        set(c, r0, '─');
        set(c, r1, '─');
    }
    for r in r0..=r1 {
        set(x0, r, '│');
        set(x1 - 1, r, '│');
    }
    set(x0, r0, '┌');
    set(x1 - 1, r0, '┐');
    set(x0, r1, '└');
    set(x1 - 1, r1, '┘');
    let name = truncate(label, wc.saturating_sub(2));
    let start = x0 + 1 + (wc - 2 - name.chars().count()) / 2;
    for (k, ch) in name.chars().enumerate() {
        set(start + k, r0, ch);
    }
    if hc >= 3 {
        let mid = r0 + (r1 - r0) / 2;
        let start = x0 + (wc - number.len()) / 2;
        for (k, ch) in number.chars().enumerate() {
            set(start + k, mid, ch);
        }
        if foc && wc >= 6 {
            set(x1 - 3, mid, '●');
        }
    }
}

/// Row `n` of the map, drawn starting at `x`.
pub fn draw_map_row(buf: &mut Buffer, body: Rect, x: u16, y: u16, row: &[MapCell], app: &App) {
    let th = &app.theme;
    for (c, cell) in row.iter().enumerate() {
        if let Some((ch, foc)) = cell {
            let style = if *foc { Style::default().fg(th.accent).add_modifier(Modifier::BOLD) } else { Style::default().fg(th.fg) };
            put(buf, body, x + c as u16, y, &ch.to_string(), style);
        }
    }
}
