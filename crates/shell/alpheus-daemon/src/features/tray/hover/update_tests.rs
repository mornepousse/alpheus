//! A tooltip against its module's redraws (the harness's rule R-42).

use super::*;

/// A clock on cells 0..5 and a window title beside it, as the bar would paint them.
fn bar(clock: &str, title: &str) -> Grid {
    let mut g = Grid::empty(40);
    let (clock_end, title_end) = (clock.len() as u16, 10 + title.len() as u16);
    g.write(0, clock_end, clock, Style::NORMAL);
    g.zone(0, clock_end, Target::Module(ModuleId::Clock));
    g.write(10, title_end, title, Style::NORMAL);
    g.zone(10, title_end, Target::Passive(ModuleId::Window));
    g
}

/// The Waybar regression class: a module that redraws under the pointer (a clock's minute, a
/// neighbour that grows elsewhere) must not close or re-arm its tooltip; only its own cells
/// moving does.
#[test]
fn a_tooltip_stays_shown_while_its_module_updates() {
    let t0 = Instant::now();
    let mut h = Hover::new();
    h.moved(over(true, &bar("12:00", "title"), 2), "HDMI-A-1", t0);
    let (_, shown_at) = h.fire(t0 + TOOLTIP_DELAY).expect("the tooltip is shown");
    // The clock ticks and the window's title grows: the clock keeps its cells.
    let updated = bar("12:01", "a longer title");
    let clock = HoverRef::Module(ModuleId::Clock);
    assert_eq!(h.target(), Some((clock, &shown_at)), "still tracked once shown");
    assert!(!zone_moved(&updated, clock, &shown_at), "an update in place never moves the tooltip's zone");
    let later = t0 + TOOLTIP_DELAY + Duration::from_secs(1);
    assert_eq!(h.moved(over(true, &updated, 3), "HDMI-A-1", later), HoverChange::Nothing, "neither closed nor armed again");
    assert_eq!(h.fire(later + TOOLTIP_DELAY), None, "and never shown twice");
    // Its own cells moving is what ends it.
    assert!(zone_moved(&bar("12:01:30", "title"), clock, &shown_at));
}
