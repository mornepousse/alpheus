//! Whole-frame checksums: a hash of the painted buffer, fonts of the test fixtures, fixed size.
//! The figures were recorded at 4bdcab79, before the surface crate took the painting, and never change with a
//! move: a different hash is a different pixel.

use super::super::*;
use super::support::*;
use crate::paint::background::Background;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_config::bar::bar_config::DEFAULT_HEIGHT;

const FLAT_BAR: u64 = 5_361_023_570_165_661_550;
const ISLAND_BAR: u64 = 8_674_957_292_989_395_138;
const BOXED_PANEL: u64 = 1_738_734_253_684_965_943;

/// FNV-1a over the buffer: enough to tell one pixel apart, with no dependency.
fn hash(px: &[u8]) -> u64 {
    px.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// The fixture bar painted at `style`, 100 columns at scale 1.
fn bar_hash(style: BarStyle) -> u64 {
    let (pal, mut p) = (distinct(), fonts());
    let mut bar = fixture_bar();
    bar.style = style;
    let grid = bar.grid("HDMI-A-1", 100);
    let groups = grid.groups().to_vec();
    let (w, h, mut px) = bar_buffer(&mut p, 100, 1, 0x5a);
    let bg = Background { style, opacity: 0.8, module_colors: ModuleColors::Full, groups: &groups, hovered: None };
    p.paint_bar(&grid, &pal, &bg, &mut px, (w, h, 1));
    hash(&px)
}

#[test]
fn a_flat_bar_paints_the_same_pixels() {
    assert_eq!(bar_hash(BarStyle::Flat), FLAT_BAR);
}

#[test]
fn an_island_bar_paints_the_same_pixels() {
    assert_eq!(bar_hash(BarStyle::Islands), ISLAND_BAR);
}

#[test]
fn a_boxed_panel_paints_the_same_pixels() {
    let (r, mut p) = (distinct(), fonts());
    let rows = vec![text_row(24, "Volume"), text_row(24, "Network  home"), text_row(24, "Battery  81 %")];
    let b = Boxed { rows, separators: vec![], divider: None, ..Boxed::default() };
    let frame = p.frame(1);
    let (w, h) = ((24.0 * p.advance(1)).ceil() as u32 + frame.extra().0, 3 * DEFAULT_HEIGHT + frame.extra().1);
    let mut px = vec![0x33u8; (w * h * 4) as usize];
    p.paint_boxed(&b, &r, &mut px, w, h, DEFAULT_HEIGHT, 1, FrameInk::Border);
    assert_eq!(hash(&px), BOXED_PANEL);
}
