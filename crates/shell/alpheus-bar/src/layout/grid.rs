//! `Grid`, the cell grid of `alpheus-surface` with the `Target` a click on a zone reaches.
//!
//! The grid itself (cells, styles, blocks, `write`) is in `alpheus-surface`, which knows no module
//! and no tray item; this file names the grid whose zones reach a `Target` (`target.rs`; a zone is
//! `zone.rs`) and re-exports the rest under the paths the daemon always used.
//!
//! Never:
//! - let a text from outside into a cell unchecked: `Grid::write` cleans and measures it;
//! - keep a zone for a module that drew nothing: a click must never reach a module that is not
//!   there (`every_click_on_a_full_bar_stays_on_the_allowlist` clicks every zone of a full bar).
//!
//! See: docs/ARCHITECTURE.md ("The core"), docs/features/bar.md.

use crate::layout::target::Target;
pub use alpheus_surface::grid::*;

/// The bar's grid: its zones target a module, a workspace or a tray icon.
pub type Grid = cells::Grid<Target>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::zone::Zone;
    use alpheus_config::bar::module_id::ModuleId;
    use alpheus_sources::session::tray::item_key::ItemKey;
    use alpheus_surface::grid::style::Style;

    #[test]
    fn zone_at_finds_the_icon_cells() {
        let key = |n: u32| ItemKey { owner: format!(":1.{n}"), path: "/StatusNotifierItem".into() };
        let mut g = Grid::empty(10);
        g.zone(1, 2, Target::TrayItem(key(1)));
        g.zone(3, 5, Target::TrayItem(key(2))); // a two-cell glyph
        assert_eq!(g.zone_at(0), None);
        assert_eq!(g.zone_at(1), Some(&Zone { start: 1, end: 2, target: Target::TrayItem(key(1)) }));
        assert_eq!(g.zone_at(2), None, "the blank cell between icons");
        let wide = Zone { start: 3, end: 5, target: Target::TrayItem(key(2)) };
        assert_eq!((g.zone_at(3), g.zone_at(4)), (Some(&wide), Some(&wide)), "both cells give the whole zone");
        assert_eq!(g.zone_at(5), None);
        assert_eq!(g.target_at(4), Some(&Target::TrayItem(key(2))), "target_at agrees");
    }

    #[test]
    fn accent_style_and_module_target() {
        assert_eq!(Style::ACCENT.code(), 'a');
        let mut g = Grid::empty(4);
        g.zone(1, 3, Target::Module(ModuleId::Volume));
        assert_eq!(g.target_at(2), Some(&Target::Module(ModuleId::Volume)));
    }

    #[test]
    fn each_module_gets_the_zone_it_drew() {
        let mut g = Grid::empty(10);
        let t = Target::Workspace { reference: "4".into(), output: "HDMI-A-1".into() };
        g.zone(2, 5, t.clone());
        g.zone(6, 6, t.clone()); // empty: ignored
        assert_eq!(g.target_at(1), None);
        assert_eq!(g.target_at(2), Some(&t));
        assert_eq!(g.target_at(4), Some(&t));
        assert_eq!(g.target_at(5), None);
        assert_eq!(g.zones().len(), 1);
    }
}
