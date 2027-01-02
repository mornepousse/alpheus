//! The bar's placed shapes end to end (`halo`, `tab`, `wings`, `float-islands`, `notch`): where the
//! compositor puts windows and the calendar, what an output resize or a style switch repaints.

use super::*;

/// A check on a screenshot.
type Check<'a> = &'a dyn Fn(&Ppm) -> bool;

/// Writes `style` into theme.toml and waits for the daemon's reload line.
fn restyle(d: &Daemon, config: &Path, style: &str) {
    write_atomically(config, "theme.toml", &format!("theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"{style}\"\n"));
    assert!(d.wait_for(&format!("theme reloaded: catppuccin, dark, style {style}"), DELAY), "{:?}", d.log());
}

/// The tree node with `app_id`, if any.
fn tree_node(sway: &Sway, app_id: &str) -> Option<serde_json::Value> {
    fn find(v: &serde_json::Value, app_id: &str) -> Option<serde_json::Value> {
        if v.get("app_id").and_then(|a| a.as_str()) == Some(app_id) {
            return Some(v.clone());
        }
        ["nodes", "floating_nodes"].iter().filter_map(|k| v.get(*k).and_then(|n| n.as_array())).flatten().find_map(|c| find(c, app_id))
    }
    find(&serde_json::from_slice(&sway.ipc_raw(4, b"")).ok()?, app_id)
}

/// A window without a title bar, so that its top is the top of what the bar leaves free.
fn open_window(sway: &Sway, app_id: &str) -> TestWindow {
    sway.command("default_border none");
    TestWindow::open(sway, app_id, "Shape")
}

/// The top of the window `app_id` in layout px, from `get_tree`.
fn window_top(sway: &Sway, app_id: &str) -> Option<i64> {
    tree_node(sway, app_id)?.get("rect")?.get("y")?.as_i64()
}

/// Whether the window `app_id` holds the seat's focus.
fn is_focused(sway: &Sway, app_id: &str) -> bool {
    tree_node(sway, app_id).and_then(|n| n.get("focused").and_then(|f| f.as_bool())) == Some(true)
}

/// The bounding box (left, top, right, bottom, inclusive) of what differs between two screenshots
/// from row `from` down.
fn changed_box(before: &Ppm, after: &Ppm, from: u32) -> Option<(u32, u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for y in from..after.height.min(before.height) {
        for x in 0..after.width.min(before.width) {
            if before.at(x, y) != after.at(x, y) {
                let (l, t, r, b) = found.unwrap_or((x, y, x, y));
                found = Some((l.min(x), t.min(y), r.max(x), b.max(y)));
            }
        }
    }
    found
}

/// A window's top, and the calendar's rectangle (what a click on the clock at `click` draws from
/// row `from` down), under `style` on a fresh sway whose bar shows `ready` once painted.
fn window_and_calendar(
    name: &str,
    style: &str,
    click: (u32, u32),
    ready: impl Fn(&Ppm, [u8; 3], [u8; 3]) -> bool,
) -> (i64, (u32, u32, u32, u32)) {
    let (sway, _hypr, d, config, behind) = shape_bar(name);
    restyle(&d, &config, style);
    let mocha = bar_bg("catppuccin");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| ready(s, mocha, behind)), "{style} painted: {:?}", d.log());
    let _window = open_window(&sway, "alpheus-shape");
    assert!(wait_until(|| window_top(&sway, "alpheus-shape").is_some_and(|y| y > 0)), "{style}: the window is placed");
    let window = window_top(&sway, "alpheus-shape").unwrap();
    thread::sleep(Duration::from_millis(300));
    let before = sway.screenshot("HEADLESS-1").expect("screenshot");
    sway.click(click.0, click.1, "button1");
    assert!(d.wait_for("calendar shown", DELAY), "{style}: {:?}", d.log());
    let from = window as u32;
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| changed_box(&before, s, from).is_some()),
        "{style}: the calendar is drawn: {:?}",
        d.log()
    );
    thread::sleep(Duration::from_millis(300));
    let after = sway.screenshot("HEADLESS-1").expect("screenshot");
    (window, changed_box(&before, &after, from).expect("the calendar"))
}

/// A band floating below the top edge (the margin, or `halo`'s glow, above it): the middle column
/// is not `bar_bg` in its first row, and is from row 10 down.
fn floated(s: &Ppm, mocha: [u8; 3], _behind: [u8; 3]) -> bool {
    s.at(s.width / 2, 1).is_some_and(|p| p != mocha) && s.at(s.width / 2, 10) == Some(mocha)
}

/// `halo` hangs its band where `floating` does: the same window top and the same calendar rectangle
/// (the calendar anchors on the band, not on the glow's room above it).
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn halo_places_windows_and_the_calendar_like_floating() {
    let floating = window_and_calendar("shape-cmp-floating", "floating", (640, 16), floated);
    let halo = window_and_calendar("shape-cmp-halo", "halo", (640, 16), floated);
    assert_eq!(floating.0, 28, "floating: windows start at 6 + 22");
    assert_eq!(halo, floating, "window top and calendar rectangle");
}

/// `notch`: the surface starts at the top edge (the clock's tab reaches row 0, the side bands start
/// 6 px down), the zone is 6 + 22, windows start at 28, and a click on the centred clock opens the
/// calendar right under the bar.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn notch_reaches_the_top_and_reserves_its_rows() {
    let centre = |s: &Ppm| s.width / 2;
    let tab = |s: &Ppm, _: [u8; 3], behind: [u8; 3]| s.at(centre(s), 0).is_some_and(|p| p != behind) && s.at(20, 0) == Some(behind);
    let (window, calendar) = window_and_calendar("shape-notch", "notch", (640, 16), tab);
    assert_eq!(window, 28, "the zone is the margin and the bar");
    assert_eq!(calendar.1, 28, "the calendar opens under the bar: {calendar:?}");
}

/// `wings` keeps the top edge: the zone is the bar alone, the gap between the wings shows what is
/// behind.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn wings_reserve_the_bar_alone() {
    let (sway, _hypr, mut d, config, behind) = shape_bar("shape-wings");
    restyle(&d, &config, "wings");
    let mocha = bar_bg("catppuccin");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| wings(s, mocha, behind)), "{:?}", d.log());
    let _window = open_window(&sway, "alpheus-shape");
    assert!(wait_until(|| window_top(&sway, "alpheus-shape") == Some(22)), "{:?}", window_top(&sway, "alpheus-shape"));
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

/// The first row from the left edge in `bar_bg`, and the right end a gap.
fn wings(s: &Ppm, mocha: [u8; 3], behind: [u8; 3]) -> bool {
    s.at(0, 0) == Some(mocha) && s.at(s.width - 60, MIDDLE) == Some(behind)
}

/// `float-islands` reserves what `floating` does (6 + 22), and a click in a gap between its islands
/// goes to the bar: no window takes the focus, no popup opens.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn float_islands_reserve_like_floating_and_a_gap_click_leaves_the_focus() {
    let (sway, _hypr, mut d, config, behind) = shape_bar("shape-float-islands");
    restyle(&d, &config, "float-islands");
    let mocha = bar_bg("catppuccin");
    let islands = |s: &Ppm| {
        s.at(s.width - 60, MIDDLE + 6) == Some(behind) && s.at(s.width / 2, 2) == Some(behind) && s.at(21, 16).is_some_and(|p| p != behind)
    };
    assert!(sway.wait_for_screen("HEADLESS-1", islands), "{:?} {mocha:?}", d.log());
    let _a = open_window(&sway, "alpheus-a");
    let _b = open_window(&sway, "alpheus-b");
    assert!(
        wait_until(|| window_top(&sway, "alpheus-a") == Some(28) && window_top(&sway, "alpheus-b") == Some(28)),
        "windows start at 6 + 22"
    );
    sway.command("[app_id=alpheus-a] focus");
    assert!(wait_until(|| is_focused(&sway, "alpheus-a")));
    sway.click(1280 - 60, 6 + MIDDLE, "button1");
    thread::sleep(Duration::from_millis(500));
    assert!(is_focused(&sway, "alpheus-a"), "a click in the gap changed the focus");
    assert_eq!(d.count("calendar shown"), 0, "{:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

/// `tab` hangs from the top 48 px in from each side, the zone being the bar. The output then
/// shrinks under 296 px: the bar is re-placed with no inset, painted again, not left frozen.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn tab_loses_its_inset_when_the_output_shrinks() {
    let (sway, _hypr, mut d, config, behind) = shape_bar("shape-tab-resize");
    restyle(&d, &config, "tab");
    let mocha = bar_bg("catppuccin");
    let inset = |s: &Ppm| {
        s.at(47, 0) == Some(behind)
            && s.at(48, 0) == Some(mocha)
            && s.at(s.width - 49, 0) == Some(mocha)
            && s.at(s.width - 48, 0) == Some(behind)
    };
    assert!(sway.wait_for_screen("HEADLESS-1", inset), "{:?}", d.log());
    assert!(wait_until(|| sway.workspace_y() == Some(22)), "the zone is the bar: {:?}", sway.workspace_y());
    sway.command("output HEADLESS-1 resolution 280x400");
    let spans = |s: &Ppm| s.width == 280 && s.at(0, 0) == Some(mocha) && s.at(279, 0) == Some(mocha);
    assert!(sway.wait_for_screen("HEADLESS-1", spans), "narrow: the band spans the output: {:?}", d.log());
    assert!(wait_until(|| sway.workspace_y() == Some(22)), "{:?}", sway.workspace_y());
    sway.command("output HEADLESS-1 resolution 1280x720");
    assert!(sway.wait_for_screen("HEADLESS-1", inset), "wide again: the inset is back: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}

/// Switching `flat` → `wings` → `tab` → `floating` at run time: each bar repaints after its
/// configure, and the calendar open on the old bar is closed by the restyle each time.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn switching_between_split_shapes_repaints_each_and_closes_the_popup() {
    let (sway, _hypr, mut d, config, behind) = shape_bar("shape-switches");
    let mocha = bar_bg("catppuccin");
    sway.click(CLOCK_AT.0, CLOCK_AT.1, "button1");
    assert!(d.wait_for_count("calendar shown", 1, DELAY), "{:?}", d.log());
    let tab = |s: &Ppm| s.at(47, 0) == Some(behind) && s.at(48, 0) == Some(mocha) && s.at(s.width - 60, MIDDLE) == Some(mocha);
    let steps: [(&str, (u32, u32), Check); 3] = [
        ("wings", CLOCK_AT, &|s| wings(s, mocha, behind)),
        ("tab", CLOCK_AT, &tab), // the inset moves no centred clock
        ("floating", (CLOCK_AT.0, CLOCK_AT.1 + 6), &|s| floated(s, mocha, behind)),
    ];
    for (n, (style, click, painted)) in steps.into_iter().enumerate() {
        restyle(&d, &config, style);
        assert!(d.wait_for_count("popup closed (restyled)", n + 1, DELAY), "{style}: {:?}", d.log());
        assert!(sway.wait_for_screen("HEADLESS-1", painted), "{style} repainted after its configure: {:?}", d.log());
        sway.click(click.0, click.1, "button1");
        assert!(d.wait_for_count("calendar shown", n + 2, DELAY), "{style}: the calendar opens on the new bar: {:?}", d.log());
    }
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar carries on");
}
