use super::*;
use crate::features::launcher::config::LauncherConfig;
use crate::painter::row_y;
use alpheus_common::launcher_ipc::{Reply, decode_reply};
use std::ffi::OsString;
use std::io::Read;

fn apps() -> Launcher {
    Launcher::for_apps(LauncherConfig::default(), Vec::new(), history::History::empty(200), 0)
}

fn script() -> Launcher {
    Launcher::for_script(LauncherConfig::default(), None, vec!["a".into(), "b".into()])
}

/// The launcher's box is the panel's: one size for every mode (a menu with one mode a tab row
/// shorter), decided at open and never moved by the selection.
#[test]
fn the_launcher_box_is_the_panels_size() {
    let (columns, rows) = view::panel_room(200, 60);
    let panel = view::tools_layout(200, 60, (columns, rows));
    let all = open_layout(200, 60, &apps());
    assert_eq!((all.columns, all.rows, all.tabs), (panel.columns, panel.rows, true), "All has the Tools panel's box");
    assert_eq!(all.preview_columns, 0, "no preview pane: the card is the panel's");
    let one = open_layout(200, 60, &script());
    assert_eq!((one.columns, one.rows, one.tabs), (panel.columns, panel.rows - 1, false), "one mode: no tab row");
}

#[test]
fn a_small_output_still_fits() {
    for mode in [apps(), script()] {
        let b = open_layout(80, 24, &mode);
        assert!(b.columns <= 80 && b.rows <= 24 && b.rows >= 7, "{b:?}");
        assert!(view::pane_lines(&b) >= 1, "a line for the list: {b:?}");
    }
    // Tiny outputs: the box may pass them, never the pane's one line; huge ones saturate.
    for (columns, rows) in [(200, 12), (200, 3), (1, 1), (0, 0), (u16::MAX, u16::MAX)] {
        for mode in [apps(), script()] {
            let b = open_layout(columns, rows, &mode);
            assert!(view::pane_lines(&b) >= 1, "{columns} x {rows}: a line for the list: {b:?}");
            assert!(b.list_rows >= 1, "{columns} x {rows}: {b:?}");
        }
    }
}

/// A frame as the workstation's font measures it at scale 1 (8.25 px cells, 22 px rows).
fn frame1() -> Frame {
    Frame { side: 4, top: 7, bottom: 6, stroke: 1, radius: 6 }
}

#[test]
fn a_layout_refitted_to_a_configured_size_fills_it_and_never_exceeds_it() {
    // 495 × 330 logical px at 8.25 px × 22 px cells: 61 × 16 cells, ring included, fill the room
    // the panel's box (104 × 22 at most) is cut to.
    let b = layout_within((495, 330), &apps(), 8.25, 22, 1, &frame1());
    assert_eq!((b.columns, b.rows), (61, 16), "the panel's box is cut to the room the frame leaves");
    let (w, h) = layout_size(&b, 8.25, 22, 1, &frame1());
    assert_eq!((w, h), (487 + 8, 14 * 22 + 13), "59 × 14 cells and the pixel frame: the rest of 495 × 330 is the painter's to share");
    assert!(w <= 495 && h <= 330, "never past the imposed size: {w} × {h}");
    let b = layout_within((400, 200), &apps(), 8.25, 22, 1, &frame1());
    let (w, h) = layout_size(&b, 8.25, 22, 1, &frame1());
    assert!(w <= 400 && h <= 200, "never painted past the configured size: {w} × {h}");
    assert!(b.list_rows >= 1);
}

#[test]
fn a_press_maps_to_the_layouts_cells_and_the_margin_hits_none() {
    let f = frame1();
    // The box is 495 × 321 in 499 × 321, its cells centred: 2 px more on each side, none above.
    let size = (499, 321);
    let b = layout_within(size, &apps(), 8.25, 22, 1, &f);
    assert_eq!((b.columns, b.rows), (61, 16));
    let hit = |x: f64, y: f64| hit_cell((x, y), 1, 8.25, 22, &f, &b, size);
    // The first pixel of the first cell is the layout's cell (1, 1): the ring is the frame.
    assert_eq!(hit(6.0, 7.0), Some((1, 1, 0)));
    assert_eq!(hit(5.0, 7.0), None, "the margin is as wide as the share says");
    // The third result row, a few columns in.
    assert_eq!(hit(6.0 + 8.25 * 5.5, 7.0 + 22.0 * 3.5), Some((6, 4, 4)));
    // The margin: left, top, and the frame's other two sides.
    assert_eq!(hit(1.0, 40.0), None);
    assert_eq!(hit(40.0, 6.0), None);
    assert_eq!(hit(498.0, 40.0), None, "right margin");
    assert_eq!(hit(40.0, 320.0), None, "bottom margin");
    // And a press there is no click: `view::hit` never sees it.
    let mut l = apps();
    l.set_list_rows(usize::from(b.list_rows));
    assert_eq!(hit(0.0, 0.0).and_then(|(c, r, e)| view::hit(&l, &b, c, r, e)), None);
}

/// The press knows where in its row it landed, in eighths of the row: the eighth `k` starts at the
/// physical row the painter puts a row nudged `k` at (`row_y`), so the pixel there reports `k` and
/// the pixel just above `k - 1`, at both scales.
#[test]
fn a_press_reports_the_eighth_of_its_row() {
    for scale in [1_i32, 2] {
        let e = scale as u32;
        let (advance, rh) = (8.25 * scale as f32, 22 * e);
        let f = Frame { side: 4 * e, top: 7 * e, bottom: 6 * e, stroke: e, radius: 6 * e };
        let size = (499, 321);
        let b = layout_within(size, &apps(), 8.25, 22, scale, &f);
        let cells = (b.columns - 2, b.rows - 2);
        let fitted = f.fitted(cells, advance, rh, (size.0 * e, size.1 * e));
        let hit = |physical_y: u32| hit_cell((20.0, f64::from(physical_y) / f64::from(e) + 0.01), scale, advance, rh, &f, &b, size);
        let (slot, top) = (2_usize, fitted.top);
        for k in 0..8_i16 {
            let y = row_y(top, slot, k, rh);
            let (_, row, got) = hit(y).expect("inside the box");
            assert_eq!((row, got), (slot as u16 + 1, k as u8), "scale {scale}: the pixel row the painter puts nudge {k} at");
            if k > 0 {
                let (_, row, above) = hit(y - 1).expect("inside the box");
                assert_eq!((row, above), (slot as u16 + 1, k as u8 - 1), "scale {scale}: just above nudge {k}");
            }
        }
        let last = hit(top + (slot as u32 + 1) * rh - 1).expect("the row's last pixel row");
        assert_eq!(last.2, 7, "scale {scale}: the last pixel row");
    }
}

/// Inside a size the compositor imposed (495 × 330), the box's cells fit in what the
/// frame leaves and the rest of the room is shared evenly: the same margin on both sides.
#[test]
fn an_imposed_size_leaves_even_margins() {
    let (advance, rh, size) = (8.25_f32, 22_u32, (495_u32, 330_u32));
    let b = layout_within(size, &apps(), advance, rh, 1, &frame1());
    let cells = (b.columns - 2, b.rows - 2);
    let fitted = frame1().fitted(cells, advance, rh, size);
    let content = ((f32::from(cells.0) * advance).ceil() as u32, u32::from(cells.1) * rh);
    let (right, bottom) = (size.0 - fitted.side - content.0, size.1 - fitted.top - content.1);
    assert!(fitted.side.abs_diff(right) <= 1, "left {} px, right {right} px", fitted.side);
    assert!(fitted.top.abs_diff(bottom) <= 1, "top {} px, bottom {bottom} px", fitted.top);
    assert_eq!(fitted.top + content.1 + fitted.bottom, size.1, "the frame's insets add up to the whole height");
    assert!(content.0 + 2 * frame1().side <= size.0 && content.1 + frame1().top + frame1().bottom <= size.1, "never past the size");
}

/// `release_memory` must run only
/// after `model` is already gone, not before — otherwise malloc_trim
/// sees nothing new to give back.
#[test]
fn pool_failure_order_replies_then_drops_the_model_then_releases_memory() {
    let order: std::cell::RefCell<Vec<&str>> = std::cell::RefCell::new(Vec::new());
    pool_failure_order(|| order.borrow_mut().push("reply"), || order.borrow_mut().push("drop"), || order.borrow_mut().push("release"));
    assert_eq!(
        order.into_inner(),
        ["reply", "drop", "release"],
        "the model must be gone before release_memory runs, so it actually frees pages"
    );
}

#[test]
fn a_scale_change_keeps_a_compositor_imposed_size_untouched() {
    // Without an imposed size: the whole output.
    let (free, free_size) = resized_layout(None, (1920, 1080), &apps(), 8.25, 22, 1, &frame1());
    assert_eq!(free_size, layout_size(&free, 8.25, 22, 1, &frame1()), "no constraint: sized from the output alone");
    // With one: the imposed logical size wins outright, whatever the output is —
    // a scale change must not quietly widen the box back out past what the
    // compositor already dictated.
    let (within, wanted) = resized_layout(Some((400, 200)), (1920, 1080), &apps(), 8.25, 22, 1, &frame1());
    assert_eq!(wanted, (400, 200), "the compositor's own size, unaffected by the output");
    assert_eq!(within, layout_within((400, 200), &apps(), 8.25, 22, 1, &frame1()), "the same refit a configure already uses");
}

#[test]
fn keyboard_errors_are_logged_except_an_unsupported_capability() {
    assert!(
        !should_log_keyboard_error(&KeyboardError::Seat(SeatError::UnsupportedCapability(
            smithay_client_toolkit::seat::Capability::Keyboard
        ))),
        "no keyboard yet: launcher_bind_keyboard retries once the capability appears, nothing to log every time"
    );
    assert!(should_log_keyboard_error(&KeyboardError::InvalidKeymap));
    assert!(should_log_keyboard_error(&KeyboardError::Seat(SeatError::DeadObject)));
}

#[test]
fn close_reasons_have_log_texts() {
    use CloseReason::*;
    let all = [Escape, Toggle, Close, FocusLost, ClickOutside, Activated, OutputGone, Replaced, Error];
    assert_eq!(
        all.map(CloseReason::text),
        ["escape", "toggle", "close", "focus lost", "click outside", "activated", "output gone", "replaced", "error"]
    );
}

#[test]
fn closing_reasons_reply_cancelled_to_a_waiting_client() {
    use CloseReason::*;
    for reason in [Escape, Toggle, Close, FocusLost, ClickOutside, Activated, OutputGone, Replaced] {
        let (pending, mut client) = Pending::pair();
        reply_on_close(Some(pending), reason);
        let mut bytes = Vec::new();
        client.read_to_end(&mut bytes).unwrap();
        assert_eq!(decode_reply(&bytes).unwrap(), Reply::Cancelled, "{reason:?}: the script sees Esc (exit 1)");
    }
    let (pending, mut client) = Pending::pair();
    reply_on_close(Some(pending), Error);
    let mut bytes = Vec::new();
    client.read_to_end(&mut bytes).unwrap();
    assert!(matches!(decode_reply(&bytes).unwrap(), Reply::Error(_)), "a launcher error is not a cancel");
    reply_on_close(None, Escape); // nobody waiting: nothing to do, no panic
}

#[test]
fn the_history_path_is_none_when_the_history_is_off() {
    let state = Path::new("/state/alpheus");
    let on = LauncherConfig::default();
    assert_eq!(history_path_for(&on, state), Some(history::history_path(state)));
    let off = LauncherConfig { history: 0, ..LauncherConfig::default() };
    assert_eq!(history_path_for(&off, state), None, "history = 0: never read, never written");
}

/// `Launcher::path_dirs`: the model's doc already says the host sets `path_dirs` from the same
/// `ScanEnv` the scan uses, so the command preview shows the full path from the very first
/// frame, before the scan itself has even delivered a catalog. The directory walk stays
/// async (`scan::scan`, a short-lived thread): only `ScanEnv::from_env` — reading
/// $PATH, no filesystem walk — runs synchronously at open.
#[test]
fn open_path_dirs_uses_the_scan_s_path_for_the_app_launcher_only() {
    let var = |k: &str| (k == "PATH").then(|| OsString::from("/a:/b"));
    assert_eq!(open_path_dirs(false, var), [PathBuf::from("/a"), PathBuf::from("/b")], "the app launcher: $PATH, split and kept in order");
    assert_eq!(open_path_dirs(true, var), Vec::<PathBuf>::new(), "a script menu runs nothing: no $PATH needed");
}

/// Ownership of a surface event is
/// decided from `open`/`is_box`/`is_scrim` alone — computed outside any
/// guard — never from whether launcher code then panics.
#[test]
fn owns_surface_requires_an_open_launcher_and_a_matching_identity() {
    assert!(!owns_surface(false, true, true), "closed: never ours, whatever the identity checks say");
    assert!(owns_surface(true, true, false), "the box");
    assert!(owns_surface(true, false, true), "a scrim");
    assert!(!owns_surface(true, false, false), "open, but neither surface matches: the bar's own");
}

// --- the panel's box size (docs/features/tools-menu.md, "The command panel") ---

use crate::features::launcher::tools::catalog::{Catalog, Context};
use crate::keys::Key;

/// Every built-in a default launcher.toml shows with these answers.
fn builtins() -> Context<'static> {
    Context { quick: true, timer: true, lock: true, session: true, shutdown: true, captures: true, diagnostics: true, ..Context::default() }
}

fn tools_open(text: &str) -> Launcher {
    let config = LauncherConfig::from_text(text).unwrap();
    let catalog = Catalog::build(&config.tools, &builtins(), &mut |_| {});
    Launcher::for_tools(config, catalog, history::History::empty(200), 0)
}

/// A Mod+Space open with the Tools catalog, as `launcher_open_apps` builds it.
fn apps_with_tools(text: &str) -> Launcher {
    let config = LauncherConfig::from_text(text).unwrap();
    let catalog = Catalog::build(&config.tools, &builtins(), &mut |_| {});
    let mut l = Launcher::for_apps(config, Vec::new(), history::History::empty(200), 0);
    l.set_tools(catalog);
    l
}

#[test]
fn a_tools_open_is_sized_to_its_panel() {
    let mut l = tools_open("");
    open_panel_for_open(232, 49, &mut l);
    let size = l.panel_size().expect("a --tools open opens the panel");
    let b = open_layout(232, 49, &l);
    assert_eq!(b, view::tools_layout(232, 49, size));
    assert_eq!(b.columns, view::PANEL_COLUMNS + 2, "the panel's full width on a wide output");
    assert!(b.columns <= 232 * 9 / 10 && b.rows <= 49 * 8 / 10, "{b:?}");
}

#[test]
fn the_box_keeps_its_size_from_panel_to_search() {
    let mut l = tools_open("[[tools.entry]]\nname = \"Ping\"\nrun = [\"ping\", \"{text}\"]\nask = \"Host\"\n");
    open_panel_for_open(232, 49, &mut l);
    let at_open = open_layout(232, 49, &l);
    assert!(l.panel_size().is_some(), "the panel is opened at open");
    for c in "/w".chars() {
        l.key(Key::Char(c));
    }
    assert_eq!(l.query, "w", "searching");
    assert_eq!(open_layout(232, 49, &l), at_open, "typing never resizes the box");
    l.key(Key::Backspace);
    l.key(Key::Backspace);
    // Another tab, then a tool's prompt (a level below the root): the box stays.
    l.key(Key::Tab);
    assert_eq!(l.tools().unwrap().panel().map(|p| p.active), Some(1), "the second tab");
    assert_eq!(open_layout(232, 49, &l), at_open, "a tab never resizes the box");
    for c in "/ping".chars() {
        l.key(Key::Char(c));
    }
    l.key(Key::Enter);
    assert!(!l.tools().unwrap().at_root(), "a level below the root");
    assert_eq!(open_layout(232, 49, &l), at_open, "a level never resizes the box");
    let size = layout_size(&at_open, 8.25, 22, 1, &frame1());
    assert_eq!(layout_within(size, &l, 8.25, 22, 1, &frame1()), at_open, "its own size refits to the same layout");
}

#[test]
fn rows_no_longer_sizes_the_box() {
    let capped = "rows = 4\n";
    let mut apps = apps_with_tools(capped);
    open_panel_for_open(232, 49, &mut apps);
    let mut tools = tools_open(capped);
    open_panel_for_open(232, 49, &mut tools);
    assert_eq!(open_layout(232, 49, &apps), open_layout(232, 49, &tools), "`rows` caps the results listed, not the box");
    assert!(open_layout(232, 49, &apps).list_rows > 4);
}

#[test]
fn panel_off_draws_the_launcher_box() {
    let mut l = tools_open("[tools]\npanel = false\n");
    open_panel_for_open(232, 49, &mut l);
    assert!(l.panel_size().is_none(), "off: never opened");
    assert_eq!(open_layout(232, 49, &l), view::launcher_layout(232, 49, true), "the launcher's box, the panel's size");
}

#[test]
fn a_mod_space_open_never_opens_the_panel() {
    let mut l = apps_with_tools("");
    let today = open_layout(232, 49, &l);
    open_panel_for_open(232, 49, &mut l);
    assert!(l.panel_size().is_none(), "Mod+Space keeps today's Tools root");
    assert_eq!(open_layout(232, 49, &l), today, "and the same size");
    l.key(Key::Char('/'));
    let unopened = {
        let mut m = apps_with_tools("");
        m.key(Key::Char('/'));
        m.tool_rows().iter().map(|r| r.id).collect::<Vec<_>>()
    };
    assert!(!l.tools().unwrap().at_panel(), "the `/` prefix shows no panel");
    assert_eq!(l.tool_rows().iter().map(|r| r.id).collect::<Vec<_>>(), unopened, "today's root rows");
    assert_eq!(open_layout(232, 49, &l), today, "the `/` prefix never resizes the box");
}

#[test]
fn an_output_too_short_for_the_panel_shows_today_s_box() {
    let mut l = tools_open("");
    open_panel_for_open(232, 6, &mut l);
    assert!(l.panel_size().is_none(), "no room: no panel");
    assert!(!l.letters_live(), "nor its letters");
    let unopened = tools_open("");
    assert_eq!(open_layout(232, 6, &l), open_layout(232, 6, &unopened), "today's box");
}
