//! `ResourcesPopup`, the open popup: its rows, its keys and the pointer.

use crate::resources::{
    figure::{figure, look},
    layout::{BLOCK, GRAPH_ROWS, WIDTH, blocks, monitor_row, mount_label},
    resources_action::ResourcesAction,
    series::graph_series,
};
use alpheus_bar::input::button::Button;
use alpheus_bar::input::popup_pointer::PopupPointer;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::layout::segments::icon_style;
use alpheus_bar::widgets::boxed::{Boxed, Graph};
use alpheus_bar::widgets::row::Row;
use alpheus_bar::widgets::{boxed, row};
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_config::modules::resources::{ResourcesConfig, resource_item::ResourceItem};
use alpheus_sources::resources::readings::Resources;
use alpheus_surface::keys::key::Key;

/// The open popup's own state: whether `Monitor…` is selected, and whether it is there at all
/// (`[actions] resources` empty: no row, no separator, nothing to select or run).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourcesPopup {
    pub selected: bool,
    pub monitor: bool,
}

/// A popup with the `Monitor…` row, which is what the default `[actions] resources` gives.
impl Default for ResourcesPopup {
    fn default() -> Self {
        Self::new(true)
    }
}

impl ResourcesPopup {
    /// A popup with the `Monitor…` row when `monitor`, which is then selected: the first row of the
    /// list, as in every popup.
    pub fn new(monitor: bool) -> Self {
        Self { selected: monitor, monitor }
    }

    /// The rows, `WIDTH` cells wide inside `boxed::boxed`'s ring: the header, a block per item of
    /// `show` (kept whether or not it has a figure, so the size never changes: see docs/decisions.md,
    /// "Every resources item keeps its block in the popup"), and, with the row, a separator and
    /// `Monitor…`. The graphs are set after `boxed`, in its coordinates (it drops the ring's first
    /// row and column).
    pub fn render(&self, r: &Resources, c: &ResourcesConfig) -> Boxed {
        let columns = WIDTH + 2;
        let mut rows = vec![Grid::empty(columns)];
        let mut header = Grid::empty(columns);
        header.write(2, WIDTH, "Resources", Style::BOLD);
        // 60 samples of `interval` seconds make `interval` minutes. See docs/decisions.md, "The
        // resources popup spans 60 times the interval".
        let span = format!("last {} min", c.interval);
        // Right-aligned: `saturating_sub` stops at 0 for a span wider than the row.
        header.write(WIDTH.saturating_sub(text_width(&span)), WIDTH, &span, Style::MUTED);
        rows.push(header);
        let blocks = blocks(c);
        for &(item, index) in &blocks {
            let (icon, hue, name) = look(item);
            let mut g = Grid::empty(columns);
            // The icon always shows its hue, whatever `module_colors` says, as in the privacy
            // popup (`ModuleColors::Icons` is passed for that).
            let x = g.write(2, WIDTH, &icon.to_string(), icon_style(ModuleColors::Icons, hue, Style::NORMAL));
            // The figure's pieces are right-aligned as one run: its width first, then each piece
            // is written where the last one ended.
            let pieces = figure(item, index, r);
            let mut width: u16 = 0;
            for (text, _) in &pieces {
                width += text_width(text);
            }
            // A listed path names its block, cut from the left to leave a cell before the figure.
            match c.disk_mounts.get(index).filter(|_| item == ResourceItem::Disk) {
                Some(path) => {
                    g.write(x + 1, WIDTH, &mount_label(path, WIDTH.saturating_sub(width + 1).saturating_sub(x + 1)), Style::NORMAL)
                }
                None => g.write(x + 1, WIDTH, name, Style::NORMAL),
            };
            let mut x = WIDTH.saturating_sub(width);
            for (text, style) in &pieces {
                x = g.write(x, WIDTH, text, *style);
            }
            rows.push(g);
            // The graph's own rows are blank here: the painter draws the graph over them.
            for _ in 0..GRAPH_ROWS {
                rows.push(Grid::empty(columns));
            }
        }
        rows.push(Grid::empty(columns));
        let mut separators = Vec::new();
        if self.monitor {
            // The separator sits on the blank row just pushed, above `Monitor…`.
            separators.push(rows.len() - 1);
            let mut monitor = Grid::empty(columns);
            let row =
                Row { icon: None, icon_style: Style::NORMAL, text: "Monitor…", right: "", style: Style::NORMAL, selected: self.selected };
            row::row(&mut monitor, 1, columns - 1, &row);
            rows.push(monitor);
            rows.push(Grid::empty(columns));
        }
        let mut boxed = boxed::boxed(&rows, &separators, None);
        for (i, &(item, index)) in blocks.iter().enumerate() {
            boxed.graphs.push(Graph {
                row: 2 + BLOCK * i,
                col: 1,
                width: WIDTH - 2,
                rows: GRAPH_ROWS,
                series: graph_series(item, index, &r.history),
            });
        }
        boxed
    }

    /// Selects `Monitor…`: Redraw when that changed something, Nothing when it was already
    /// selected or there is no such row.
    fn select(&mut self) -> ResourcesAction {
        if !self.monitor {
            return ResourcesAction::Nothing;
        }
        if self.selected {
            return ResourcesAction::Nothing;
        }
        self.selected = true;
        ResourcesAction::Redraw
    }

    /// ↓ ↑ Tab Shift+Tab Home End select `Monitor…`, Enter and Space run it once selected, Escape
    /// closes; every other key does nothing. `Monitor…` is selected when the popup opens, as the first
    /// row of every popup, so an Enter at once runs it.
    pub fn key(&mut self, k: Key) -> ResourcesAction {
        match k {
            Key::Escape => ResourcesAction::Close,
            Key::Up | Key::Down | Key::Tab | Key::BackTab | Key::Home | Key::End => self.select(),
            Key::Enter | Key::Char(' ') if self.selected => ResourcesAction::Monitor,
            _ => ResourcesAction::Nothing,
        }
    }

    /// The pointer on content row `row` (`None`: off every cell): hovering `Monitor…` selects it, a
    /// left press on it runs it; anything else does nothing.
    pub fn pointer(&mut self, row: Option<u16>, kind: PopupPointer, c: &ResourcesConfig) -> ResourcesAction {
        if !self.monitor || row != Some(monitor_row(c)) {
            return ResourcesAction::Nothing;
        }
        match kind {
            PopupPointer::Motion => self.select(),
            PopupPointer::Press(Button::Left) => ResourcesAction::Monitor,
            _ => ResourcesAction::Nothing,
        }
    }
}
