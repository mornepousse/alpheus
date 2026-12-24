use super::super::pointer::*;
use crate::layout::grid::group::Group;
use alpheus_common::theme::settings::style::BarStyle;

/// The glow around halo's band is not clickable, nor hoverable: left, right and top of it.
#[test]
fn a_click_in_the_halo_glow_does_nothing() {
    let (w, h) = (1276, 22);
    let halo = |x, y| on_band(BarStyle::Halo, x, y, w, h);
    assert!(halo(4.0, 4.0) && halo(1271.9, 25.9) && halo(600.0, 10.0), "the band");
    assert!(!halo(3.9, 10.0), "left glow");
    assert!(!halo(1272.0, 10.0), "right glow");
    assert!(!halo(600.0, 3.9), "top glow");
    assert!(!halo(600.0, 26.0), "below the band");
    // Floating's margin lies outside its surface: every other style takes the whole surface it has.
    assert!(on_band(BarStyle::Floating, 0.0, 0.0, w, h));
}

/// The notch's surface starts at the output's top: the clock's tab is clickable from its first
/// row, the bar down to its band's bottom, and the popups hang from that bottom (6 + the bar),
/// with no shift in x.
#[test]
#[expect(clippy::float_cmp, reason = "whole pixels minus a whole inset: exact in f64")]
fn the_notch_takes_its_whole_top_and_popups_hang_below_its_band() {
    let notch = |x, y| on_band(BarStyle::Notch, x, y, 1268, 22);
    assert!(notch(600.0, 0.0) && notch(600.0, 27.9) && notch(0.0, 10.0), "the tab, the band");
    assert!(!notch(600.0, 28.0), "below the band");
    assert_eq!(band_x(BarStyle::Notch, 10.0), 10.0);
    let p = alpheus_vocab::popup::placement::Placement { anchor_x: 100, anchor_width: 20, bar_height: 22, width: 50, height: 60 };
    assert_eq!(
        p.inside(crate::layout::placement::band_offset(BarStyle::Notch)),
        alpheus_vocab::popup::placement::Placement { bar_height: 28, ..p }
    );
}

/// A popup hangs under the band's cells: the anchor moves with the band, in x and down to the band's bottom.
#[test]
fn a_popup_anchor_follows_the_band() {
    let p = alpheus_vocab::popup::placement::Placement { anchor_x: 100, anchor_width: 20, bar_height: 22, width: 50, height: 60 };
    assert_eq!(
        (p.inside((0, 0)), p.inside((4, 4))),
        (p, alpheus_vocab::popup::placement::Placement { anchor_x: 104, bar_height: 26, ..p })
    );
}

/// Halo's cells start 4 px into the surface; every other style's start at its edge.
#[test]
#[expect(clippy::float_cmp, reason = "whole pixels minus a whole inset: exact in f64")]
fn only_halo_shifts_the_pointer() {
    for style in BarStyle::ALL {
        let want = if style == BarStyle::Halo { 6.0 } else { 10.0 };
        assert_eq!(band_x(style, 10.0), want, "{style:?}");
    }
}

use crate::layout::grid::group_kind::GroupKind;

fn groups() -> Vec<Group> {
    let g = |kind, start, end| Group { kind, start, end, hue: None };
    vec![g(GroupKind::Workspaces, 1, 4), g(GroupKind::Clock, 5, 9)]
}

/// Motions inside one block ask for no repaint; entering, crossing into another block and
/// leaving each ask for one; the gap between blocks counts as off.
#[test]
fn hover_repaints_only_on_group_change() {
    let (groups, mut slot) = (groups(), None);
    let mut moved = |col| hover_group(&mut slot, BarStyle::Dividers, "DP-1", &groups, col);
    assert!(moved(Some(2)), "entering a block");
    assert!(!moved(Some(2)) && !moved(Some(3)) && !moved(Some(1)), "motion inside it");
    assert!(moved(Some(6)), "crossing into the next block");
    assert!(!moved(Some(8)), "motion inside that one");
    assert!(moved(Some(4)), "into the gap between blocks: it leaves the block");
    assert!(!moved(Some(4)) && !moved(Some(0)), "and motion in free space is quiet");
    assert!(moved(Some(2)), "entering again");
    assert!(moved(None), "leaving the bar");
    assert!(!moved(None), "nothing more once left");
}

/// Another output's pointer leaving does not clear the block hovered elsewhere.
#[test]
fn a_leave_elsewhere_keeps_the_hover() {
    let (groups, mut slot) = (groups(), None);
    assert!(hover_group(&mut slot, BarStyle::Dividers, "DP-2", &groups, Some(2)));
    assert!(!hover_group(&mut slot, BarStyle::Dividers, "DP-1", &groups, None));
    assert_eq!(slot, Some(("DP-2".to_string(), 1)));
}

/// No other style follows the pointer: no repaint, and nothing kept.
#[test]
fn no_hover_repaint_under_other_styles() {
    let groups = groups();
    for style in BarStyle::ALL.into_iter().filter(|s| *s != BarStyle::Dividers) {
        let mut slot = Some(("DP-1".to_string(), 1));
        for col in [Some(2), Some(6), None] {
            assert!(!hover_group(&mut slot, style, "DP-1", &groups, col), "{style:?}");
        }
        assert_eq!(slot, None, "{style:?} keeps no hover");
    }
}
