//! Tests of the popup's rows, its keys and the pointer.

use crate::resources::{
    layout::{GRAPH_ROWS, WIDTH, monitor_row},
    popup::ResourcesPopup,
    resources_action::ResourcesAction,
    tests::support::{resources_with_history, row_texts},
};
use alpheus_bar::input::button::Button;
use alpheus_bar::input::popup_pointer::PopupPointer;
use alpheus_bar::layout::grid::hue::Hue;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_config::modules::resources::{
    ResourcesConfig,
    resource_item::ResourceItem::{Disk, Gpu, Net},
};
use alpheus_sources::resources::{history::HISTORY, net_rate::NetRate, readings::Resources, sample::Sample};
use alpheus_surface::keys::key::Key;

#[test]
fn the_default_items_give_a_header_three_blocks_and_the_monitor_row() {
    let s = Sample { cpu: Some(12), memory: Some(61), memory_total: Some(155), temperature: Some(54), ..Sample::default() };
    let r = resources_with_history(&[s; 60]);
    let c = ResourcesConfig::default();
    let b = ResourcesPopup::default().render(&r, &c);
    let t = row_texts(&b);
    assert_eq!(b.rows.len(), 12);
    assert_eq!(b.separators, [10]);
    assert!(t[0].starts_with(" Resources") && t[0].ends_with("last 2 min"), "{:?}", t[0]);
    assert!(t[1].ends_with("12%") && t[1].contains("CPU"), "{:?}", t[1]);
    assert!(t[4].ends_with("6.1G of 15.5G") && t[4].contains("Memory"), "{:?}", t[4]);
    assert!(t[7].ends_with("54°") && t[7].contains("Temperature"), "{:?}", t[7]);
    for blank in [2, 3, 5, 6, 8, 9, 10] {
        assert_eq!(t[blank], "", "row {blank}");
    }
    assert_eq!(t[11], " Monitor…");
    assert_eq!(monitor_row(&c), 11);
    assert_eq!(b.cells(), (WIDTH, 12));
    assert_eq!(b.graphs.len(), 3);
    for (g, (row, hue)) in b.graphs.iter().zip([(2usize, Hue::Orange), (5, Hue::Yellow), (8, Hue::Red)]) {
        assert_eq!((g.row, g.col, g.width, g.rows), (row, 1, 38, GRAPH_ROWS), "{hue:?}");
        assert_eq!(g.series.len(), 1);
        assert_eq!(g.series[0].points.len(), HISTORY);
        assert_eq!(g.series[0].ink, Tint::Hue(hue));
        assert!(g.series[0].fill);
    }
    assert_eq!(b.graphs[0].series[0].points[HISTORY - 1], Some(120), "the newest at the right edge");
    // The icon in its hue, the name plain.
    assert_eq!(b.rows[1].cells()[1].style, Style::hue(Hue::Orange));
    assert_eq!(b.rows[4].cells()[1].style, Style::hue(Hue::Yellow));
    assert_eq!(b.rows[7].cells()[1].style, Style::hue(Hue::Red));
}

#[test]
fn an_item_with_no_figure_keeps_its_block_so_the_size_never_changes() {
    let c = ResourcesConfig { show: vec![Net, Disk, Gpu], ..ResourcesConfig::default() };
    let empty = ResourcesPopup::default().render(&Resources::default(), &c);
    let t = row_texts(&empty);
    for row in [1, 4, 7] {
        assert!(t[row].ends_with('—'), "{:?}", t[row]);
    }
    assert_eq!(empty.graphs[0].series.len(), 2, "the net graph has down and up");
    assert_eq!((empty.graphs[1].series.len(), empty.graphs[2].series.len()), (1, 1));
    let (down, up) = (&empty.graphs[0].series[0], &empty.graphs[0].series[1]);
    assert_eq!((down.ink, down.fill), (Tint::Hue(Hue::Cyan), true));
    assert_eq!((up.ink, up.fill), (Tint::FgDim, false));
    let full = Sample { net: Some(NetRate { down: 5, up: 6 }), disks: [Some(40), None, None, None], gpu: Some(50), ..Sample::default() };
    let with = ResourcesPopup::default().render(&resources_with_history(&[full]), &c);
    assert_eq!(with.cells(), empty.cells(), "the size never depends on the figures");
    assert_eq!(row_texts(&with).len(), row_texts(&empty).len());
}

#[test]
fn the_header_span_follows_the_interval() {
    for (interval, want) in [(1u64, "last 1 min"), (60, "last 60 min")] {
        let c = ResourcesConfig { interval, ..ResourcesConfig::default() };
        let b = ResourcesPopup::default().render(&Resources::default(), &c);
        assert!(row_texts(&b)[0].ends_with(want), "{interval}: {:?}", row_texts(&b)[0]);
    }
}

#[test]
fn resources_popup_opens_on_its_first_row() {
    assert!(ResourcesPopup::default().selected, "Monitor… is the one row, selected at open");
    assert!(!ResourcesPopup::new(false).selected, "no row, nothing selected");
}

#[test]
fn the_keys_run_the_monitor_row_and_never_move_off_it() {
    let mut p = ResourcesPopup::default();
    assert_eq!(p.key(Key::Enter), ResourcesAction::Monitor, "selected at open");
    assert_eq!(p.key(Key::Char(' ')), ResourcesAction::Monitor);
    for k in [Key::Down, Key::Up, Key::Tab, Key::BackTab, Key::Home, Key::End] {
        assert_eq!(p.key(k), ResourcesAction::Nothing, "{k:?}: the only row, no wrap");
        assert!(p.selected, "{k:?}");
    }
    assert_eq!(p.key(Key::Escape), ResourcesAction::Close);
    assert_eq!(p.key(Key::Char('x')), ResourcesAction::Nothing);
}

#[test]
fn the_selection_band_spans_the_monitor_row() {
    let c = ResourcesConfig::default();
    let p = ResourcesPopup::default();
    let b = p.render(&Resources::default(), &c);
    assert_eq!(b.rows[usize::from(monitor_row(&c))].styles(), "S".repeat(usize::from(WIDTH)));
}

#[test]
fn the_pointer_selects_and_runs_the_monitor_row() {
    let c = ResourcesConfig::default();
    let m = monitor_row(&c);
    let mut p = ResourcesPopup::default();
    assert_eq!(p.pointer(Some(m), PopupPointer::Motion, &c), ResourcesAction::Nothing, "already selected at open");
    assert!(p.selected);
    assert_eq!(p.pointer(Some(m), PopupPointer::Press(Button::Left), &c), ResourcesAction::Monitor);
    assert_eq!(p.pointer(Some(0), PopupPointer::Press(Button::Left), &c), ResourcesAction::Nothing);
    assert_eq!(p.pointer(Some(m), PopupPointer::Press(Button::Right), &c), ResourcesAction::Nothing);
    for kind in [PopupPointer::Scroll(1), PopupPointer::Leave] {
        assert_eq!(p.pointer(Some(m), kind, &c), ResourcesAction::Nothing, "{kind:?}");
        assert_eq!(p.pointer(None, kind, &c), ResourcesAction::Nothing);
    }
    assert_eq!(p.pointer(None, PopupPointer::Motion, &c), ResourcesAction::Nothing);
    let mut fresh = ResourcesPopup { selected: false, monitor: true };
    assert_eq!(fresh.pointer(Some(m), PopupPointer::Press(Button::Left), &c), ResourcesAction::Monitor, "a press needs no hover first");
    assert_eq!(fresh.pointer(Some(m), PopupPointer::Motion, &c), ResourcesAction::Redraw, "a hover selects it");
    assert!(fresh.selected);
}

/// `[actions] resources` empty: no separator, no `Monitor…`, nothing to select, run or hover.
#[test]
fn no_monitor_row_without_a_command() {
    let c = ResourcesConfig::default();
    let mut p = ResourcesPopup::new(false);
    let b = p.render(&Resources::default(), &c);
    assert_eq!(b.rows.len(), 10, "the header, three blocks, one blank");
    assert!(b.separators.is_empty());
    assert!(row_texts(&b).iter().all(|t| !t.contains("Monitor")), "{:?}", row_texts(&b));
    for k in [Key::Down, Key::Up, Key::Tab, Key::BackTab, Key::Home, Key::End, Key::Enter, Key::Char(' ')] {
        assert_eq!(p.key(k), ResourcesAction::Nothing, "{k:?}");
    }
    assert!(!p.selected);
    // The row the button would have been on, and a left press on it.
    let m = monitor_row(&c);
    assert_eq!(p.pointer(Some(m), PopupPointer::Motion, &c), ResourcesAction::Nothing);
    assert_eq!(p.pointer(Some(m), PopupPointer::Press(Button::Left), &c), ResourcesAction::Nothing);
    assert_eq!(p.key(Key::Escape), ResourcesAction::Close);
    let with = ResourcesPopup::new(true).render(&Resources::default(), &c);
    assert_eq!(with.rows.len(), 12);
}
