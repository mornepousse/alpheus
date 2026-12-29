//! Tests of the open menu: the keys, the question, the pointer, the digits and the grid.

use crate::power::{
    menu::Power,
    power_action::PowerAction,
    power_entry::PowerEntry,
    power_row::USER_GLYPH,
    tests::support::{all_four_commands_set, digit, row_texts, user, with_rows},
};
use alpheus_bar::launch::confirm::{CONFIRM, CONFIRM_AFTER};
use alpheus_bar::launch::session::{REBOOT, Session};
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::layout::icons::POWER;
use alpheus_bar::widgets::boxed::ShapeKind;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_surface::keys::key::Key;
use std::time::{Duration, Instant};

/// A user row with `confirm` asks, ignores a second activation inside 0.4 s, and runs on one
/// from 0.4 s to 3 s later; one without runs at once.
#[test]
fn a_confirm_user_row_asks_then_confirms_0_4_to_3_s_later() {
    let t = Instant::now();
    let c = with_rows(vec![user("Quit", false), user("Hold", true)]);
    let mut p = Power::new(&c).unwrap();
    assert_eq!(p.press(4, t), PowerAction::Redraw, "the first press asks");
    assert_eq!(p.question, Some((PowerEntry::User(1), t + CONFIRM)));
    assert_eq!(row_texts(&p.render())[4], format!(" {USER_GLYPH} Hold? ⏎"));
    assert_eq!(p.press(4, t + Duration::from_millis(100)), PowerAction::Nothing, "a double click never confirms");
    assert_eq!(p.key(Key::Enter, false, t + CONFIRM_AFTER), PowerAction::RunAndClose(PowerEntry::User(1)), "0.4 s on: it runs");
    let mut p = Power::new(&c).unwrap();
    assert_eq!(p.press(4, t), PowerAction::Redraw);
    assert_eq!(p.due(t + CONFIRM), PowerAction::Redraw, "3 s later the question goes");
    assert_eq!(p.press(4, t + CONFIRM), PowerAction::Redraw, "and the next press asks again");
    let mut p = Power::new(&c).unwrap();
    assert_eq!(p.press(3, t), PowerAction::RunAndClose(PowerEntry::User(0)), "a plain row runs at once");
    // Another row's question never confirms this one.
    let mut p = Power::new(&c).unwrap();
    p.press(2, t);
    assert_eq!(p.press(4, t + CONFIRM_AFTER), PowerAction::Redraw, "power off's question is not this row's");
}

#[test]
fn power_menu_opens_on_its_first_row() {
    let p = Power::new(&all_four_commands_set()).unwrap();
    assert_eq!(p.selected, Some(0), "the first row, as every list");
    let b = p.render();
    let w = usize::from(p.width());
    assert_eq!(b.rows[0].styles()[..w - 5], "S".repeat(w - 5), "and drawn selected");
}

#[test]
fn the_keys_move_clamped_from_the_first_row() {
    let t = Instant::now();
    let mut p = Power::new(&all_four_commands_set()).unwrap();
    assert_eq!(p.key(Key::Up, false, t), PowerAction::Nothing, "the top: no wrap");
    assert_eq!(p.key(Key::Down, false, t), PowerAction::Redraw);
    assert_eq!(p.selected, Some(1));
    p.selected = Some(0);
    for k in [Key::Tab, Key::Down, Key::CtrlN] {
        assert_eq!(p.key(k, false, t), PowerAction::Redraw, "{k:?} moves down");
    }
    assert_eq!(p.selected, Some(3));
    assert_eq!(p.key(Key::Tab, false, t), PowerAction::Nothing, "the end: no wrap");
    assert_eq!(p.key(Key::BackTab, false, t), PowerAction::Redraw);
    assert_eq!(p.selected, Some(2), "Shift+Tab moves up");
    p.selected = None;
    assert_eq!(p.key(Key::Up, false, t), PowerAction::Redraw);
    assert_eq!(p.selected, Some(3), "↑ from nothing selected (a cleared selection): the last");
    assert_eq!(p.key(Key::Escape, false, t), PowerAction::Close);
    let b = p.render();
    let w = usize::from(p.width());
    assert_eq!(b.rows[3].styles()[..w - 5], "S".repeat(w - 5), "the selection band across the row up to its capsule");
    assert_eq!(&b.rows[3].styles()[w - 5..], "..m..", "the gap, the capsule and the pad stay off the band (the digit muted)");
    assert_eq!(&b.rows[0].styles()[1..2], "a", "the glyph in the accent");
}

#[test]
fn lock_and_log_out_run_at_once() {
    let t = Instant::now();
    let mut p = Power::new(&all_four_commands_set()).unwrap();
    assert_eq!(p.key(Key::Enter, false, t), PowerAction::RunAndClose(PowerEntry::Session(Session::Lock)), "open on the first row");
    p.key(Key::Down, false, t);
    assert_eq!(p.key(Key::Char(' '), false, t), PowerAction::RunAndClose(PowerEntry::Session(Session::Logout)), "Space too");
}

/// Reboot and power off ask; a second activation counts from 0.4 s to 3 s; the question is in
/// the warning colour; its timer exists only while it is pending.
#[test]
fn power_off_asks_and_a_second_activation_confirms_it() {
    let t = Instant::now();
    let mut p = Power::new(&BarConfig::default()).unwrap();
    p.selected = Some(2);
    assert_eq!(p.deadline(), None, "no question: no timer");
    assert_eq!(p.key(Key::Enter, false, t), PowerAction::Redraw, "the first activation asks");
    assert_eq!(p.question, Some((PowerEntry::Session(Session::Poweroff), t + CONFIRM)));
    assert_eq!(p.deadline(), Some(t + CONFIRM), "the timer waits for it");
    let b = p.render();
    assert_eq!(row_texts(&b)[2], format!(" {POWER} Power off? ⏎"));
    assert_eq!(&b.rows[2].styles()[1..15], "w".repeat(14), "in warn, glyph to ⏎");
    assert_eq!(p.key(Key::Enter, false, t + Duration::from_millis(100)), PowerAction::Nothing, "a double Enter never confirms");
    assert_eq!(p.press(2, t + Duration::from_millis(200)), PowerAction::Nothing, "nor a double click");
    assert_eq!(p.question, Some((PowerEntry::Session(Session::Poweroff), t + CONFIRM)), "the question stays, its 3 s unchanged");
    assert_eq!(
        p.key(Key::Enter, false, t + CONFIRM_AFTER),
        PowerAction::RunAndClose(PowerEntry::Session(Session::Poweroff)),
        "0.4 s on: it runs"
    );
    let mut p = Power::new(&BarConfig::default()).unwrap();
    assert_eq!(p.press(1, t), PowerAction::Redraw, "a press on reboot asks");
    assert_eq!(row_texts(&p.render())[1], format!(" {REBOOT} Reboot? ⏎"));
    assert_eq!(
        p.press(1, t + Duration::from_secs(2)),
        PowerAction::RunAndClose(PowerEntry::Session(Session::Reboot)),
        "a second press inside 3 s runs it"
    );
}

#[test]
fn a_held_enter_acts_once() {
    let t = Instant::now();
    let mut p = Power::new(&BarConfig::default()).unwrap();
    p.selected = Some(2);
    p.key(Key::Enter, false, t);
    assert_eq!(p.key(Key::Enter, true, t + Duration::from_millis(600)), PowerAction::Nothing, "the repeat never confirms");
    assert_eq!(p.key(Key::Char(' '), true, t + Duration::from_millis(650)), PowerAction::Nothing);
    assert!(p.question.is_some(), "and leaves the question");
    assert_eq!(p.key(Key::Up, true, t + Duration::from_millis(700)), PowerAction::Redraw, "a held arrow moves (and cancels)");
    assert_eq!(p.question, None);
}

/// Moving the selection, another entry, a key or 3 s passing cancels the question.
#[test]
fn moving_another_entry_a_key_or_3_s_cancel_the_question() {
    let t = Instant::now();
    let asking = || {
        let mut p = Power::new(&BarConfig::default()).unwrap();
        p.selected = Some(2);
        p.key(Key::Enter, false, t);
        p
    };
    let mut p = asking();
    assert_eq!(p.key(Key::Up, false, t), PowerAction::Redraw, "↑");
    assert_eq!((p.question, p.selected), (None, Some(1)), "moved, cancelled");
    let mut p = asking();
    assert_eq!(p.key(Key::Down, false, t), PowerAction::Redraw, "↓ at the end: no move, but cancelled");
    assert_eq!(p.question, None);
    let mut p = asking();
    assert_eq!(p.key(Key::Char('x'), false, t), PowerAction::Redraw, "any other key");
    assert_eq!(p.question, None);
    let mut p = asking();
    assert_eq!(p.hover(2), PowerAction::Nothing, "hovering its own row keeps it");
    assert!(p.question.is_some());
    assert_eq!(p.hover(0), PowerAction::Redraw, "hovering another row moves the selection");
    assert_eq!(p.question, None);
    let mut p = asking();
    assert_eq!(p.press(1, t + CONFIRM_AFTER), PowerAction::Redraw, "a press on reboot asks reboot's own question");
    assert_eq!(p.question, Some((PowerEntry::Session(Session::Reboot), t + CONFIRM_AFTER + CONFIRM)));
    let mut p = asking();
    assert_eq!(p.press(0, t + CONFIRM_AFTER), PowerAction::RunAndClose(PowerEntry::Session(Session::Lock)), "lock runs at once");
    let mut p = asking();
    assert_eq!(p.due((t + CONFIRM).checked_sub(Duration::from_millis(1)).unwrap()), PowerAction::Nothing);
    assert_eq!(p.due(t + CONFIRM), PowerAction::Redraw, "3 s later the question goes");
    assert_eq!((p.question, p.deadline()), (None, None), "and its timer");
    assert_eq!(row_texts(&p.render())[2], format!(" {POWER} Power off"), "the row back");
    assert_eq!(p.key(Key::Enter, false, t + CONFIRM), PowerAction::Redraw, "the next Enter asks again, never runs");
}

/// Escape with a question pending still closes the menu: cancelling the question only asks for
/// a redraw when the key would otherwise do nothing.
#[test]
fn escape_closes_the_menu_even_while_a_question_is_pending() {
    let t = Instant::now();
    let mut p = Power::new(&BarConfig::default()).unwrap();
    p.selected = Some(2);
    p.key(Key::Enter, false, t);
    assert!(p.question.is_some());
    assert_eq!(p.key(Key::Escape, false, t), PowerAction::Close);
    assert_eq!(p.question, None, "and the question is gone with it");
}

#[test]
fn the_pointer_selects_and_presses_entries_only() {
    let t = Instant::now();
    let mut p = Power::new(&BarConfig::default()).unwrap();
    assert_eq!(p.hover(1), PowerAction::Redraw);
    assert_eq!(p.selected, Some(1));
    assert_eq!(p.hover(1), PowerAction::Nothing, "the same row: no repaint");
    assert_eq!(p.hover(3), PowerAction::Nothing, "below the last entry");
    assert_eq!(p.press(3, t), PowerAction::Nothing);
    assert_eq!(p.selected, Some(1));
    assert_eq!(p.press(2, t), PowerAction::Redraw, "a press on power off asks");
    assert_eq!(p.selected, Some(2), "and selects its row");
    assert_eq!(p.press(0, t), PowerAction::RunAndClose(PowerEntry::Session(Session::Lock)), "a left press activates");
}

/// `1` on Lock, which does not ask: it runs at once.
#[test]
fn a_digit_runs_a_row_that_does_not_ask() {
    let t = Instant::now();
    let mut p = Power::new(&BarConfig::default()).unwrap();
    assert_eq!(digit(&mut p, '1', t), PowerAction::RunAndClose(PowerEntry::Session(Session::Lock)));
    let mut p = Power::new(&with_rows(vec![user("Quit", false)])).unwrap();
    assert_eq!(digit(&mut p, '4', t), PowerAction::RunAndClose(PowerEntry::User(0)), "a user row by its digit");
}

/// `3` on Reboot asks and selects it; the same digit 0.1 s later does nothing, 0.4 s later runs
/// it; another digit asks its own row's question, never confirms the first.
#[test]
fn a_digit_on_a_row_that_asks_needs_the_same_digit_again() {
    let t = Instant::now();
    let reboot = PowerEntry::Session(Session::Reboot);
    let mut p = Power::new(&all_four_commands_set()).unwrap();
    assert_eq!(digit(&mut p, '3', t), PowerAction::Redraw, "the first press asks");
    assert_eq!((p.selected, p.question), (Some(2), Some((reboot, t + CONFIRM))));
    assert_eq!(digit(&mut p, '3', t + Duration::from_millis(100)), PowerAction::Nothing, "a quick second press never confirms");
    assert_eq!(p.question, Some((reboot, t + CONFIRM)), "the question stays, its 3 s unchanged");
    assert_eq!(digit(&mut p, '3', t + CONFIRM_AFTER), PowerAction::RunAndClose(reboot), "0.4 s on: it runs");
    let mut p = Power::new(&all_four_commands_set()).unwrap();
    digit(&mut p, '3', t);
    let later = t + Duration::from_millis(500);
    assert_eq!(digit(&mut p, '4', later), PowerAction::Redraw, "another digit asks its own row");
    assert_eq!((p.selected, p.question), (Some(3), Some((PowerEntry::Session(Session::Poweroff), later + CONFIRM))));
    // Enter confirms the question a digit asked, as for a press.
    assert_eq!(p.key(Key::Enter, false, later + CONFIRM_AFTER), PowerAction::RunAndClose(PowerEntry::Session(Session::Poweroff)));
    // Escape still closes, its question gone with it.
    let mut p = Power::new(&all_four_commands_set()).unwrap();
    digit(&mut p, '4', t);
    assert_eq!(p.key(Key::Escape, false, t), PowerAction::Close);
}

/// A digit past the rows, and `0`, do nothing (and drop a pending question, as any other key).
#[test]
fn a_digit_past_the_rows_does_nothing() {
    let t = Instant::now();
    let mut p = Power::new(&BarConfig::default()).unwrap();
    for d in ['4', '9', '0'] {
        assert_eq!(digit(&mut p, d, t), PowerAction::Nothing, "{d}");
    }
    assert_eq!((p.selected, p.question), (Some(0), None));
    digit(&mut p, '3', t);
    assert!(p.question.is_some());
    assert_eq!(digit(&mut p, '7', t + CONFIRM_AFTER), PowerAction::Redraw, "past the rows: the question dropped");
    assert_eq!(p.question, None);
}

/// A held digit never acts: neither the first activation nor the confirming one.
#[test]
fn a_held_digit_never_acts() {
    let t = Instant::now();
    let mut p = Power::new(&BarConfig::default()).unwrap();
    assert_eq!(p.key(Key::Char('1'), true, t), PowerAction::Nothing, "a held 1 never locks");
    assert_eq!(p.key(Key::Char('3'), true, t), PowerAction::Nothing, "nor asks");
    assert_eq!((p.selected, p.question), (Some(0), None));
    digit(&mut p, '3', t);
    assert_eq!(p.key(Key::Char('3'), true, t + CONFIRM_AFTER), PowerAction::Nothing, "the repeat never confirms");
    assert!(p.question.is_some(), "and leaves the question");
}

/// Twelve rows (the four fixed, eight of the user's): a capsule with its digit at the right of
/// rows 1 to 9 only, each on its own row.
#[test]
fn rows_past_nine_have_no_capsule() {
    let mut c = all_four_commands_set();
    c.power.entry = (0..8).map(|i| user(&format!("Row {i}"), false)).collect();
    let p = Power::new(&c).unwrap();
    assert_eq!(p.rows.len(), 12);
    let b = p.render();
    assert_eq!(b.shapes.len(), 9, "{:?}", b.shapes);
    for (i, s) in b.shapes.iter().enumerate() {
        assert_eq!((s.row, s.width, s.rows, s.kind), (i, 3, 1, ShapeKind::Chip(Tint::Pill)), "row {i}");
        let digit = b.rows[i].text().chars().nth(usize::from(s.col) + 1);
        assert_eq!(digit, char::from_digit(i as u32 + 1, 10), "row {i}");
        assert_eq!(usize::from(s.col + s.width + 1), usize::from(p.width()), "one pad cell after it, row {i}");
    }
    for (i, row) in b.rows.iter().enumerate().take(12).skip(9) {
        assert_eq!(row.text().trim_end(), format!(" {USER_GLYPH} Row {}", i - 4), "row {i}: its text alone");
    }
    // Selected, a row past nine has its band end where every other row's does.
    let mut p = p;
    p.selected = Some(10);
    let w = usize::from(p.width());
    let styles = p.render().rows[10].styles();
    assert_eq!((&styles[..w - 5], &styles[w - 5..]), ("S".repeat(w - 5).as_str(), "....."), "row 11's band");
}

/// The width follows the longest text: a 24-character user name shows whole, its capsule after
/// it; the default rows are as wide as Power off's question; a row's countdown line counts.
#[test]
fn the_width_fits_the_longest_row() {
    let name = "Twenty-four characters!!";
    assert_eq!(name.chars().count(), alpheus_config::panels::quick_config::POWER_NAME_MAX);
    let p = Power::new(&with_rows(vec![user(name, false)])).unwrap();
    // The pad, "• " and the name, a blank, a gap, the capsule, the pad.
    assert_eq!(p.width(), 1 + 2 + 24 + 1 + 1 + 3 + 1);
    let b = p.render();
    assert_eq!(b.cells().0, p.width());
    assert!(b.rows[3].text().contains(name), "not cut: {}", b.rows[3].text());
    let d = Power::new(&BarConfig::default()).unwrap();
    assert_eq!(d.width(), 1 + 14 + 1 + 1 + 3 + 1, "\"⏻ Power off? ⏎\" (14 cells) sets it");
    // Asking, the width does not change (the popup keeps its size).
    let mut q = Power::new(&BarConfig::default()).unwrap();
    digit(&mut q, '3', Instant::now());
    assert_eq!(q.render().cells(), d.render().cells());
    // A countdown's line, "⏻ Power off in 30 s · Esc" (25 cells), is longer than the question.
    let mut c = BarConfig::default();
    c.power.countdown = 30;
    assert_eq!(Power::new(&c).unwrap().width(), 1 + 25 + 1 + 1 + 3 + 1);
}

/// The menu as drawn: Lock, Log out, Reboot, Power off and one user row; Reboot selected, Power
/// off asking; the digits in their capsules.
#[test]
fn power_menu_with_digits_snapshot() {
    let t = Instant::now();
    let mut c = all_four_commands_set();
    c.power.entry = vec![user("Quit", false)];
    let mut p = Power::new(&c).unwrap();
    digit(&mut p, '4', t);
    p.selected = Some(2);
    let b = p.render();
    let mut out: Vec<String> = b.rows.iter().map(|g| format!("{}\n{}", g.text(), g.styles())).collect();
    out.extend(b.shapes.iter().map(|s| format!("{s:?}")));
    insta::assert_snapshot!("power_menu_with_digits", out.join("\n"));
}
