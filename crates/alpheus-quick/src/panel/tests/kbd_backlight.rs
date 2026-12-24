//! Tests of the keyboard backlight row inside the quick panel: shown only with a device, the `brightnessctl` leds-class commands, the keys, the pacing and the re-read.

use super::quick::*;
use crate::layout::line::{Line, lines};
use crate::layout::row::{Row, shown};
use crate::panel::due::Due;
use crate::panel::focus::Focus;
use crate::panel::live::Live;
use crate::panel::quick::follow::{COALESCE, SETTLE};
use crate::panel::quick::*;
use crate::panel::quick_action::QuickAction;
use alpheus_bar::input::button::Button;
use alpheus_common::radios::kbd_backlight::{Kbd, reread::KbdReread};
use alpheus_surface::keys::key::Key;
use std::time::{Duration, Instant};

/// A keyboard backlight at `level` of `max`.
#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn a_kbd(level: u8, max: u8) -> Option<Kbd> {
    Some(Kbd { device: "tpacpi::kbd_backlight".into(), level, max })
}

fn set_kbd_level(n: u8) -> QuickAction {
    run(&["brightnessctl", "--class=leds", "--device=tpacpi::kbd_backlight", "set", &n.to_string()], &format!("keyboard backlight {n}"))
}

/// The panel open on `w` with a keyboard backlight at `level` of `max`, its row selected.
fn kbd_panel(w: &World, level: u8, max: u8) -> Quick {
    let mut q = panel_opened_on(w, Focus::Top);
    q.set_kbd(a_kbd(level, max));
    q.selected = Row::KbdBacklight;
    q
}

/// The line the keyboard backlight row is drawn on.
fn kbd_line(l: &Live, q: &Quick) -> u16 {
    lines(l, q).iter().position(|x| *x == Line::Row(Row::KbdBacklight)).unwrap() as u16
}

#[test]
fn kbd_backlight_row_follows_its_device() {
    // Shown only with a device, under the brightness, drawn with its level.
    {
        let w = World::full();
        let l = w.live();
        let mut q = panel_opened_on(&w, Focus::Top);
        q.set_kbd(None);
        assert!(!shown(&l, &q).contains(&Row::KbdBacklight), "no device, no row");
        q.set_kbd(a_kbd(1, 2));
        let rows = shown(&l, &q);
        let at = rows.iter().position(|r| *r == Row::KbdBacklight).unwrap();
        assert_eq!(rows[at - 1], Row::Brightness, "right under the brightness: {rows:?}");
        assert_eq!(lines(&l, &q)[usize::from(kbd_line(&l, &q)) + 1], Line::Separator, "the last of the sliders' block");
        q.backlight = None;
        let rows = shown(&l, &q);
        assert_eq!(rows[..2], [Row::Volume, Row::KbdBacklight], "without a backlight, right under the volume: {rows:?}");
        let text = &row_texts(&rows_of(&l, &q))[usize::from(kbd_line(&l, &q))];
        assert!(text.contains(KBD_BACKLIGHT) && text.ends_with(" 50%"), "the glyph and the level in percent: {text:?}");
    }
    // A re-read that finds the device gone hides the row and the selection falls back.
    {
        let w = World::full();
        let l = w.live();
        let mut q = kbd_panel(&w, 1, 2);
        q.set_kbd_reread(KbdReread::Unreadable);
        assert_eq!(q.kbd, a_kbd(1, 2), "one failed read keeps the row");
        q.set_kbd_reread(KbdReread::Level(2));
        assert_eq!(q.kbd, a_kbd(2, 2), "changed outside alpheus");
        q.set_kbd_reread(KbdReread::Gone);
        assert_eq!(q.kbd, None);
        q.fit(&l);
        assert!(!shown(&l, &q).contains(&Row::KbdBacklight));
        assert_ne!(q.selected, Row::KbdBacklight, "the selection falls back on a shown row");
        assert!(shown(&l, &q).contains(&q.selected));
    }
}

#[test]
fn kbd_backlight_keys_clicks_and_the_wheel_ask_the_leds_class_command() {
    // The arrows step one level; the ends send nothing.
    {
        let w = World::full();
        let l = w.live();
        let mut q = kbd_panel(&w, 1, 2);
        let t = Instant::now();
        assert_eq!(q.key(&l, Key::Right, false, t), set_kbd_level(2), "one level up");
        assert_eq!(q.kbd, a_kbd(2, 2), "shown at once");
        assert_eq!(q.key(&l, Key::Right, false, later(t, 1)), QuickAction::Redraw, "already at max: no command");
        assert_eq!(q.kbd, a_kbd(2, 2));
        assert_eq!(q.key(&l, Key::Left, false, later(t, 2)), set_kbd_level(1));
        assert_eq!(q.key(&l, Key::Left, false, later(t, 3)), set_kbd_level(0), "0 is allowed: an unlit keyboard");
        assert_eq!(q.key(&l, Key::Left, false, later(t, 4)), QuickAction::Redraw, "already at 0: no command");
        assert_eq!(q.press(&l, (BAR_START, kbd_line(&l, &q)), Button::Left, later(t, 5)), QuickAction::Redraw, "4 % of 2 is 0: no command");
        assert_eq!(q.flush(), vec![], "nothing waits either");
    }
    // Enter and Space cycle, wrapping at the top; a held Enter acts once.
    {
        let w = World::full();
        let l = w.live();
        let mut q = kbd_panel(&w, 2, 2);
        let t = Instant::now();
        assert_eq!(q.key(&l, Key::Enter, false, t), set_kbd_level(0), "max wraps to 0");
        assert_eq!(q.key(&l, Key::Char(' '), false, later(t, 1)), set_kbd_level(1), "Space cycles too");
        assert_eq!(q.key(&l, Key::Enter, false, later(t, 2)), set_kbd_level(2));
        assert_eq!(q.key(&l, Key::Enter, true, later(t, 3)), QuickAction::Nothing, "a held Enter acts once");
    }
    // A click on the bar and the wheel set the nearest level.
    {
        let w = World::full();
        let l = w.live();
        let mut q = kbd_panel(&w, 0, 2);
        let y = kbd_line(&l, &q);
        let t = Instant::now();
        assert_eq!(q.press(&l, (BAR_START + 10, y), Button::Left, t), set_kbd_level(1), "50 % of 2");
        assert_eq!(q.press(&l, (BAR_START + BAR - 1, y), Button::Left, later(t, 1)), set_kbd_level(2), "the last cell");
        assert_eq!(q.press(&l, (BAR_START, y), Button::Left, later(t, 2)), set_kbd_level(0), "4 % of 2: 0");
        assert_eq!(q.press(&l, (1, y), Button::Left, later(t, 3)), QuickAction::Nothing, "the glyph is no level");
        q.selected = Row::Volume;
        assert_eq!(q.scroll(&l, Some((5, y)), -1, later(t, 4)), set_kbd_level(1), "the wheel up: one level");
        assert_eq!(q.scroll(&l, Some((5, y)), 3, later(t, 5)), set_kbd_level(0), "three notches down, one command");
    }
}

#[test]
fn kbd_backlight_is_paced_and_flushed() {
    let w = World::full();
    let l = w.live();
    let mut q = kbd_panel(&w, 100, 255);
    let t = Instant::now();
    let burst: Vec<QuickAction> = (0..5).map(|i| q.key(&l, Key::Right, i > 0, t + Duration::from_millis(20 * i))).collect();
    assert_eq!(burst[0], set_kbd_level(113), "5 % of 255: 13 levels, at once");
    assert!(burst[1..].iter().all(|a| *a == QuickAction::Redraw), "the rest wait: {burst:?}");
    assert_eq!(q.deadline(), Some(t + COALESCE));
    assert_eq!(q.due(t + COALESCE), Due { run: vec![set_kbd_level(165)], ..Due::default() }, "the latest level, once");
    assert_eq!(q.due(t + COALESCE * 2), Due { kbd: true, ..Due::default() }, "quiet: the re-read");
    q.set_kbd_reread(KbdReread::Level(150)); // read before brightnessctl wrote
    assert_eq!(q.kbd, a_kbd(165, 255), "a re-read that disagrees is kept back for SETTLE");
    assert_eq!(q.due(t + COALESCE * 2 + SETTLE), Due { kbd: true, ..Due::default() }, "one more re-read");
    q.set_kbd_reread(KbdReread::Level(150));
    assert_eq!(q.kbd, a_kbd(150, 255), "then the re-read wins");
    assert_eq!(q.deadline(), None, "nothing pending: no timer");
    let t = t + COALESCE * 3 + SETTLE;
    assert_eq!(q.key(&l, Key::Left, false, t), set_kbd_level(137), "a new window: at once");
    assert_eq!(q.key(&l, Key::Left, true, t), QuickAction::Redraw);
    assert_eq!(q.flush(), vec![set_kbd_level(124)], "closing sends what waits");
    assert_eq!(q.flush(), vec![], "once");
}

#[test]
fn kbd_backlight_logs_no_device() {
    let w = World::full();
    let l = w.live();
    let t = Instant::now();
    let mut actions = Vec::new();
    for (level, max) in [(1, 2), (100, 255)] {
        let mut q = kbd_panel(&w, level, max);
        let y = kbd_line(&l, &q);
        for (i, k) in [Key::Right, Key::Left, Key::Enter, Key::Char(' ')].into_iter().enumerate() {
            actions.push(q.key(&l, k, false, later(t, i as u32)));
            actions.push(q.key(&l, k, true, later(t, i as u32)));
        }
        actions.push(q.press(&l, (BAR_START + 5, y), Button::Left, later(t, 5)));
        actions.push(q.scroll(&l, Some((5, y)), -1, later(t, 5)));
        actions.extend(q.due(later(t, 6)).run);
        actions.push(q.key(&l, Key::Right, false, later(t, 6)));
        actions.extend(q.flush());
    }
    let whats: Vec<&String> =
        actions.iter().filter_map(|a| if let QuickAction::Run { what, .. } = a { Some(what) } else { None }).collect();
    assert!(whats.len() >= 10, "{whats:?}");
    for what in whats {
        assert!(what.starts_with("keyboard backlight "), "{what}");
        assert!(!what.contains("kbd_backlight") && !what.contains("tpacpi"), "a device name in the log: {what}");
    }
}
