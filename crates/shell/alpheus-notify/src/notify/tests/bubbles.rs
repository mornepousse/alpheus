//! Tests of the bubbles' layout: the rows, the stack, the hit map and the output rules. No Wayland and no bus:
//! each test passes the time it wants.

use crate::notify::{
    activation::{BubbleClick, activation, find},
    bubbles::{GAP, body_lines, clock, hit, holds, input_rects, moves, spans, stack, start_scale, total_height},
    center::Center,
    close_reason::CloseReason,
    effect::Effect,
    shown::Shown,
    tests::support::{NOW, entry, shown, texts},
};
use alpheus_bar::layout::grid::text_width;
use alpheus_base::sys::clock::DAY_MINUTES;
use alpheus_config::notify::notifications_config::NotificationsConfig;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;
use std::time::Instant;

fn incoming(summary: &str, urgency: Urgency) -> Incoming {
    Incoming {
        app_name: "Monitor".into(),
        replaces_id: 0,
        summary: summary.into(),
        body: String::new(),
        actions: Vec::new(),
        urgency,
        expire_ms: -1,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: None,
        value: None,
    }
}

#[test]
fn a_bubble_shows_the_glyph_the_app_and_the_time_then_the_summary_in_bold() {
    let e = entry(7, "Mailer", "Weekly report ready", "");
    let s = stack(&[shown(&e)], 40, NOW);
    assert_eq!(s.len(), 1);
    let b = &s[0];
    assert_eq!((b.id, b.revision, b.critical), (7, 1, false));
    assert_eq!(b.boxed.cells(), (42, 2), "padded: one blank cell each side; the header and the summary, no body row");
    let t = texts(&b.boxed);
    // Pad, glyph, space, "Mailer" (cells 3 to 8), then blanks up to the time at cells 36 to 40.
    assert_eq!(t[0], format!(" M Mailer{}14:02", " ".repeat(27)));
    assert_eq!(t[1], " Weekly report ready");
    assert_eq!(&b.boxed.rows[0].styles()[1..2], "a", "the glyph in the accent");
    assert_eq!(&b.boxed.rows[0].styles()[3..9], "......", "the app name plain");
    assert_eq!(&b.boxed.rows[0].styles()[36..41], "mmmmm", "the time muted, right-aligned");
    assert_eq!(&b.boxed.rows[1].styles()[1..20], "N".repeat(19), "the summary in bold");
    assert_eq!(b.boxed.rows[0].cells()[41].ch, ' ', "the right pad cell is never written over");
}

/// Past midnight, an entry from the day before shows its date: "Oct 8", or "Oct 18" one cell
/// wider, the app name cut before it; the same day, its time.
#[test]
fn an_entry_from_another_day_shows_its_date() {
    use alpheus_base::sys::clock::days_from_civil;
    let day = |y, m, d| u32::try_from(days_from_civil(y, m, d)).unwrap() * DAY_MINUTES;
    let late = day(2026, 10, 8) + 23 * 60 + 59;
    assert_eq!(clock(late, late), "23:59", "the same day");
    assert_eq!(clock(late - 1, late), "23:58");
    assert_eq!(clock(late, day(2026, 10, 9) + 1), "Oct 8", "two minutes later, past midnight");
    assert_eq!(clock(day(2026, 10, 18) + 600, day(2027, 1, 2)), "Oct 18");
    let mut e = entry(1, &"x".repeat(80), "Old", "");
    e.at = day(2026, 10, 18) + 600;
    let t = texts(&stack(&[shown(&e)], 24, day(2026, 10, 19))[0].boxed);
    assert!(t[0].ends_with(" Oct 18"), "right-aligned, a cell before it: {}", t[0]);
    assert!(t[0].contains('…'), "{}", t[0]);
}

#[test]
fn the_body_keeps_its_newlines_up_to_three_lines() {
    let e = entry(1, "Chat", "Lina", "First line\n\nSecond line\r\nThird line\nFourth line");
    let t = texts(&stack(&[shown(&e)], 40, NOW)[0].boxed);
    assert_eq!(&t[1..], [" Lina", " First line", " Second line", " Third line…"], "blank lines dropped; the cut marked");
    assert_eq!(body_lines("one\ntwo\nthree", 40), ["one", "two", "three"], "exactly three: nothing marked");
    assert!(body_lines("", 40).is_empty() && body_lines("\n \n", 40).is_empty(), "no body: no row");
    let e = entry(2, "Chat", "", "Only a body");
    assert_eq!(&texts(&stack(&[shown(&e)], 40, NOW)[0].boxed)[1..], [" Only a body"], "an empty summary takes no row");
}

#[test]
fn long_and_wide_text_is_cut_to_the_bubble_width() {
    let long = "x".repeat(80);
    let wide = "日本語の通知のとても長い件名です日本語の通知のとても長い件名です";
    let e = entry(1, &long, wide, &format!("{long}\n{wide}"));
    let b = &stack(&[shown(&e)], 24, NOW)[0];
    assert_eq!(b.boxed.cells(), (26, 4));
    for g in &b.boxed.rows {
        assert_eq!(g.width(), 26);
        assert_eq!((g.cells()[0].ch, g.cells()[25].ch), (' ', ' '), "the pad cells stay blank");
    }
    let t = texts(&b.boxed);
    assert!(t[0].ends_with("14:02"), "the time survives a long app name: {}", t[0]);
    assert!(t[0].contains('…'), "{}", t[0]);
    for row in &t[1..] {
        assert!(row.ends_with('…'), "cut: {row}");
        assert!(text_width(row.trim()) <= 24, "{row}: {} cells", text_width(row.trim()));
    }
}

#[test]
fn a_critical_bubble_is_flagged_and_its_glyph_urgent() {
    let (a, b) = (entry(1, "Mailer", "One", ""), entry(2, "Monitor", "Disk almost full", ""));
    let s = stack(&[Shown { entry: &b, critical: true }, shown(&a)], 40, NOW);
    assert_eq!(s.iter().map(|x| (x.id, x.critical)).collect::<Vec<_>>(), [(2, true), (1, false)], "the order given: newest first");
    assert_eq!(&s[0].boxed.rows[0].styles()[1..2], "u");
    assert_eq!(&s[1].boxed.rows[0].styles()[1..2], "a");
}

#[test]
fn spans_leave_a_gap_and_hit_skips_it() {
    let s = spans(&[50, 70, 40], GAP);
    assert_eq!(s, [(0, 50), (56, 70), (132, 40)]);
    assert_eq!(total_height(&s), 172);
    assert_eq!(hit(&s, 0.0), Some(0));
    assert_eq!(hit(&s, 49.9), Some(0));
    assert_eq!(hit(&s, 50.0), None, "the gap");
    assert_eq!(hit(&s, 55.9), None);
    assert_eq!(hit(&s, 56.0), Some(1));
    assert_eq!(hit(&s, 171.9), Some(2));
    assert_eq!(hit(&s, 172.0), None, "past the last");
    assert_eq!(hit(&s, -1.0), None);
    assert_eq!(hit(&s, f64::NAN), None);
    assert_eq!(input_rects(&s, 300), [(0, 0, 300, 50), (0, 56, 300, 70), (0, 132, 300, 40)], "one rect per bubble, never the gaps");
    assert!(spans(&[], GAP).is_empty());
    assert_eq!(total_height(&[]), 0);
}

/// The focused output changing while bubbles are shown.
#[test]
fn the_stack_moves_to_the_focused_output_only_when_it_changes() {
    assert!(!moves(false, Some("HEADLESS-1"), Some("HEADLESS-2")), "focus alone: they stay put");
    assert!(moves(true, Some("HEADLESS-1"), Some("HEADLESS-2")), "the stack changed: to the focused output");
    assert!(!moves(true, Some("HEADLESS-2"), Some("HEADLESS-2")));
    assert!(!moves(true, None, Some("HEADLESS-2")), "no known focus: where they are");
    assert!(moves(true, Some("HEADLESS-1"), None), "from the compositor's choice to a known focus");
}

/// With no known output (the compositor chooses), a new surface starts at scale 1,
/// whatever the outputs' scales; on a known output, at that output's.
#[test]
fn a_surface_on_an_unknown_output_starts_at_scale_1() {
    assert_eq!(start_scale(None), 1);
    assert_eq!(start_scale(Some(2)), 2);
    assert_eq!(start_scale(Some(0)), 1, "never below 1");
}

/// An output unplugged. Only the one the bubbles were placed on takes them down;
/// placed by the compositor (no output asked), they wait for its `closed`.
#[test]
fn only_the_output_holding_the_bubbles_takes_them_down() {
    assert!(holds(Some(&"HEADLESS-2"), &"HEADLESS-2"));
    assert!(!holds(Some(&"HEADLESS-2"), &"HEADLESS-1"), "another output going changes nothing");
    assert!(!holds(None, &"HEADLESS-1"), "the compositor's choice: its own closed tells");
}

/// 4 visible and 6 waiting; dismissing the top one shows the next waiting one
/// (`Center::bubbles` is the newest `max_visible` live ones), and `find` reaches both.
#[test]
fn four_shown_six_waiting_and_a_dismissal_shows_the_next() {
    let cfg = NotificationsConfig::default();
    let mut c = Center::new(&cfg, false);
    let now = Instant::now();
    let ids: Vec<u32> = (0..10).map(|n| c.notify(incoming(&format!("Alert {n}"), Urgency::Critical), now, 600)).collect();
    let shown = |c: &Center| stack(&c.bubbles(), cfg.width, NOW).iter().map(|b| b.id).collect::<Vec<_>>();
    assert_eq!(shown(&c), [ids[9], ids[8], ids[7], ids[6]], "max_visible, newest on top");
    assert_eq!(find(&c, ids[2]).map(|e| e.id), Some(ids[2]), "a waiting one is found too");
    assert_eq!(c.close(ids[9], CloseReason::Dismissed, now), [Effect::Closed(ids[9], CloseReason::Dismissed)]);
    assert_eq!(shown(&c), [ids[8], ids[7], ids[6], ids[5]], "the next waiting one shows");
    assert_eq!(activation(find(&c, ids[9]), 1), BubbleClick::Stale, "the dismissed one: a late click does nothing");
}

#[test]
fn a_value_hint_draws_a_progress_bar_row() {
    let mut e = entry(1, "Builder", "Compiling", "");
    e.value = Some(50);
    let b = &stack(&[shown(&e)], 25, NOW)[0];
    assert_eq!(b.boxed.cells(), (27, 3), "header, summary, and the progress row");
    let t = texts(&b.boxed);
    // width 25 -> 20 cells of bar (10 filled, 10 empty), 1 space, " 50%" (4 cells).
    assert_eq!(t[2], format!(" {}{}  50%", "━".repeat(10), "─".repeat(10)));
    assert_eq!(&b.boxed.rows[2].styles()[1..11], "a".repeat(10), "filled in accent");
    assert_eq!(&b.boxed.rows[2].styles()[11..21], "m".repeat(10), "track muted");
    assert_eq!(&b.boxed.rows[2].styles()[22..26], "mmmm", "percentage muted");

    e.value = Some(0);
    let zero = &stack(&[shown(&e)], 25, NOW)[0];
    assert_eq!(texts(&zero.boxed)[2], format!(" {}   0%", "─".repeat(20)));

    e.value = Some(150);
    let crit = &stack(&[Shown { entry: &e, critical: true }], 25, NOW)[0];
    assert_eq!(texts(&crit.boxed)[2], format!(" {} 100%", "━".repeat(20)), "clamped to 100%");
    assert_eq!(&crit.boxed.rows[2].styles()[1..21], "u".repeat(20), "critical bar in urgent");
}
