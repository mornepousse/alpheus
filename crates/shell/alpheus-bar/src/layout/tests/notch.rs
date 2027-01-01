//! `notch`: the clock leaves the order for a tab centred on the bar, or the bar falls back to
//! `float-islands`' layout.

use super::super::bar::*;
use crate::layout::grid::Grid;
use crate::layout::grid::group::Group;
use crate::layout::grid::group_kind::GroupKind;
use crate::layout::grid::style::Style;
use crate::layout::piece::piece;
use crate::layout::segment::Segment;
use crate::layout::segments::bar_clock;
use crate::layout::target::Target;
use crate::state::bar::Bar;
use crate::state::msg::Msg;
use alpheus_base::sys::clock::LocalTime;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_compositor::state::example::example;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};

const SUN: LocalTime = LocalTime { year: 2026, month: 10, day: 4, weekday: 0, hour: 14, minute: 5, second: 9 };

fn bar(style: BarStyle) -> Bar {
    let mut b = Bar::new(BarConfig::default());
    b.style = style;
    b.apply(Msg::Compositor(Some(example())));
    b.apply(Msg::Clock(SUN));
    b
}

fn clock_group(g: &Grid) -> Option<Group> {
    g.groups().iter().find(|b| b.kind == GroupKind::Clock).copied()
}

/// At every width the clock is centred in a tab (its text inside it, two cells of pad each side)
/// or, when it cannot keep 2 cells from the blocks on either side, left in the order. Centred
/// from 69 columns up on the default modules. The tab keeps its
/// distance from a block on the right too.
#[test]
fn notch_centres_the_clock() {
    let mut centred_right = 0;
    for columns in 40u16..=160 {
        // A small block on the left, one on the right (the free space comes before it), the clock apart.
        let block = |module, text: &str| Segment {
            module,
            pieces: vec![piece(text, Style::NORMAL)],
            elastic: false,
            target: None,
            withhold_hue: false,
        };
        let segs = [block(ModuleId::Workspaces, "1 2"), block(ModuleId::Volume, "0123456789012345")];
        if let Some(g) = lay_out_notch(&segs, &bar_clock(&bar(BarStyle::Notch)), columns, Some(1)) {
            centred_right += 1;
            check_centred(&g, columns);
        }
        let g = bar(BarStyle::Notch).grid("HDMI-A-1", columns);
        assert_eq!(g.centred(), columns >= 69, "{columns} columns");
        check_centred(&g, columns);
    }
    assert!(centred_right > 0 && centred_right < 121, "a block on the right makes it fall back at some widths");
}

fn check_centred(g: &Grid, columns: u16) {
    {
        if !g.centred() {
            return;
        }
        let c = clock_group(g).expect("a clock block");
        assert!((i32::from(c.start) + i32::from(c.end) - i32::from(columns)).abs() <= 1, "{columns} columns: {c:?} is centred");
        let text: String = g.text().chars().skip(usize::from(c.start)).take(usize::from(c.end - c.start)).collect();
        assert_eq!(text, "  Sun 4 Oct 14:05  ", "{columns} columns: the text, two cells of pad each side");
        for b in g.groups().iter().filter(|b| b.kind != GroupKind::Clock) {
            if b.start < g.split() {
                assert!(b.end + 2 <= c.start, "{columns} columns: {b:?} ends 2 cells before the tab");
            } else {
                assert!(b.start >= c.end + 2, "{columns} columns: {b:?} starts 2 cells after the tab");
            }
        }
        assert!(g.groups().windows(2).all(|w| w[0].start < w[1].start), "blocks stay in order");
    }
}

/// The window title gives way: it is cut short before the tab instead of making the bar fall back.
#[test]
fn notch_cuts_the_title_before_the_tab() {
    let g = bar(BarStyle::Notch).grid("HDMI-A-1", 100);
    let c = clock_group(&g).expect("a clock block");
    assert!(g.centred(), "centred at 100 columns");
    let title = g.groups().iter().find(|b| b.kind == GroupKind::Title).expect("a title block");
    assert!(title.end + 2 <= c.start, "the title ends at {}, the tab starts at {}", title.end, c.start);
}

/// Too narrow for the tab to keep its distance from the blocks: the clock stays in the order and
/// the layout is float-islands'.
#[test]
fn notch_falls_back_when_too_narrow() {
    for columns in [50u16, 60, 68] {
        let (n, f) = (bar(BarStyle::Notch).grid("HDMI-A-1", columns), bar(BarStyle::FloatIslands).grid("HDMI-A-1", columns));
        assert!(!n.centred(), "{columns} columns: not centred");
        assert_eq!(n, f, "{columns} columns: laid out as float-islands");
    }
}

/// Without a clock module the notch is two bands.
#[test]
fn notch_without_clock_is_two_bands() {
    let (mut n, mut f) = (bar(BarStyle::Notch), bar(BarStyle::FloatIslands));
    for b in [&mut n, &mut f] {
        b.config.modules.retain(|m| *m != ModuleId::Clock);
    }
    let g = n.grid("HDMI-A-1", 120);
    assert!(!g.centred() && clock_group(&g).is_none());
    assert_eq!(g, f.grid("HDMI-A-1", 120));
}

/// A bar with only the clock, and one with no module at all.
#[test]
fn notch_with_no_or_only_the_clock() {
    let mut b = bar(BarStyle::Notch);
    b.config.modules = vec![ModuleId::Clock];
    let g = b.grid("HDMI-A-1", 60);
    assert_eq!(g.groups().len(), 1);
    assert!(g.centred());
    b.config.modules = vec![];
    let g = b.grid("HDMI-A-1", 60);
    assert!(g.groups().is_empty() && !g.centred());
}

/// The click zone follows the clock to the centre, and the calendar anchors there.
#[test]
fn a_click_on_the_centred_clock_opens_the_calendar() {
    let clock = Target::Module(ModuleId::Clock);
    let n = bar(BarStyle::Notch).grid("HDMI-A-1", 140);
    let c = clock_group(&n).expect("a clock block");
    let zone = n.zone_at(c.start + 5).expect("a zone over the clock's text");
    assert_eq!(zone.target, clock);
    assert!((zone.start, zone.end) == (c.start + 2, c.end - 2), "the zone is the text: {zone:?} in {c:?}");
    assert_eq!(n.target_at(c.start), None, "the tab's pad is no zone");
    let f = bar(BarStyle::FloatIslands).grid("HDMI-A-1", 140);
    let old = f.zones().iter().find(|z| z.target == clock).expect("the clock's zone in the order");
    assert_ne!(old.start, zone.start, "the zone moved with the clock");
    assert_eq!(n.zones().iter().filter(|z| z.target == clock).count(), 1, "one calendar zone");
}

/// `[clock] center = true` centres the clock on non-notch styles too (`scrim`, `veil`, `flat`,
/// `float-islands`), trims the title before it, and falls back when too narrow.
#[test]
fn clock_center_works_on_scrim_veil_flat_and_split_styles() {
    for style in [BarStyle::Scrim, BarStyle::Veil, BarStyle::Flat, BarStyle::FloatIslands] {
        let mut b = bar(style);
        b.config.clock.center = true;
        let g = b.grid("HDMI-A-1", 120);
        assert!(g.centred(), "{style:?}: centred at 120 columns");
        let zone = g.zones().iter().find(|z| z.target == Target::Module(ModuleId::Clock)).expect("clock zone");
        assert!((i32::from(zone.start) + i32::from(zone.end) - 120).abs() <= 2, "{style:?}: {zone:?} centred");
        let narrow = b.grid("HDMI-A-1", 50);
        assert!(!narrow.centred(), "{style:?}: falls back when too narrow");
    }
}
