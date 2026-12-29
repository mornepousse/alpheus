//! The lock on a headless sway, with the fake authenticator. Each test starts its own sway
//! (`start_logged`: the tests read sway's own log) and its own `alpheus-lock-fake`.
//! `nix develop -c cargo test -p alpheus-lock --features fake-auth --test headless_lock -- --ignored --test-threads=1`
#![cfg(feature = "fake-auth")]

mod common;

use alpheus_common::theme::roles::Roles;
use alpheus_lock::fake::FAKE_PASSWORD;
use common::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::time::Duration;

fn bar_bg() -> [u8; 3] {
    rgb(Roles::default().bar_bg)
}

/// sway's abandoned-lock fallback: solid red.
fn red(p: Option<[u8; 3]>) -> bool {
    p.is_some_and(|[r, g, b]| r >= 200 && g <= 40 && b <= 40)
}

#[test]
#[ignore = "headless sway and grim (nix develop, --features fake-auth)"]
fn the_lock_covers_every_output_in_the_theme_background() {
    let sway = Sway::start_logged("lock-cover", 2);
    let mut l = start_locker(&sway);
    // sway says `locked` before the client has even been told of its outputs: the surfaces are the
    // ones announced next, each painted at its first configure.
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    for out in ["HEADLESS-1", "HEADLESS-2"] {
        assert!(l.wait_for(&format!("painted {out} "), DELAY), "{out}: {:?}", l.log());
    }
    assert!(sway.wait_for_log("session locked", DELAY), "sway never said it locked");
    for out in ["HEADLESS-1", "HEADLESS-2"] {
        assert!(sway.wait_for_screen(out, |s| s.at(10, 10) == Some(bar_bg())), "{out} is not covered in bar_bg");
    }
    assert_eq!(l.exit(Duration::from_millis(500)), None, "the locker stays while locked");
}

#[test]
#[ignore = "headless sway (nix develop, --features fake-auth)"]
fn a_second_locker_exits_0_at_once() {
    let sway = Sway::start_logged("lock-twice", 1);
    let first = start_locker(&sway);
    assert!(first.wait_for("session locked", DELAY), "{:?}", first.log());
    let mut second = start_locker(&sway);
    assert_eq!(second.exit(Duration::from_secs(3)), Some(0), "{:?}", second.log());
    assert!(second.log().iter().any(|l| l.contains("another alpheus-lock holds the lock")), "{:?}", second.log());
    assert!(second.children().is_empty(), "it forks nothing");
    assert!(first.alive());
}

#[test]
#[ignore = "headless sway (nix develop, --features fake-auth)"]
fn a_refused_lock_exits_2_and_never_draws() {
    let sway = Sway::start_logged("lock-refused", 1);
    let first = start_locker(&sway);
    assert!(first.wait_for("session locked", DELAY), "{:?}", first.log());
    let other = sway.runtime.join("other-runtime");
    fs::create_dir_all(&other).unwrap();
    fs::set_permissions(&other, fs::Permissions::from_mode(0o700)).unwrap();
    let mut second = start_locker_with(&sway, &LockerOptions { runtime: Some(&other), ..Default::default() });
    assert_eq!(second.exit(DELAY), Some(2), "{:?}", second.log());
    let log = second.log();
    assert!(log.iter().any(|l| l.contains("the compositor refused the lock")), "{log:?}");
    assert!(!log.iter().any(|l| l.contains("painted ")), "nothing drawn: {log:?}");
    assert!(sway.wait_for_log("Cannot lock an already locked session", DELAY));
    assert!(first.alive(), "the first lock holds");
}

#[test]
#[ignore = "headless sway and grim (nix develop, --features fake-auth)"]
fn killing_the_locker_leaves_sway_locked() {
    let sway = Sway::start_logged("lock-kill", 1);
    let mut l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    let children = l.children();
    assert_eq!(children.len(), 2, "{:?}", l.log());
    l.kill();
    assert!(sway.wait_for_log("session lock abandoned", DELAY), "sway must say the lock was abandoned, not unlocked");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| red(s.at(10, 10))), "sway's red fallback");
    for pid in children {
        assert!(wait_until(|| !process_alive(pid), Duration::from_secs(3)), "child {pid} outlived the locker");
    }
}

#[test]
#[ignore = "headless sway and grim (nix develop, --features fake-auth)"]
fn a_resized_output_stays_covered() {
    let sway = Sway::start_logged("lock-resize", 1);
    let l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(10, 10) == Some(bar_bg())), "not covered at first: {:?} {}", l.log(), sway.log());
    // A new mode: a new configure, the background follows at once and the content is recentred.
    sway.command("output HEADLESS-1 mode 1024x600");
    // Everything but the centre (where the content is) is bar_bg: the corners and the edges' middles.
    let covered = |s: &Ppm| {
        s.width == 1024
            && s.height == 600
            && (0..600).all(|y| (0..1024).all(|x| (200..824).contains(&x) && (100..500).contains(&y) || s.at(x, y) == Some(bar_bg())))
    };
    assert!(sway.wait_for_screen("HEADLESS-1", covered), "the resized output is not covered in bar_bg: {:?}", l.log());
    assert!(l.alive());
}

#[test]
#[ignore = "headless sway and grim (nix develop, --features fake-auth)"]
fn an_output_plugged_in_while_locked_is_covered_at_once() {
    let sway = Sway::start_logged("lock-hotplug", 1);
    let l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    sway.command("create_output");
    assert!(l.wait_for("covering HEADLESS-2", DELAY), "{:?}", l.log());
    assert!(sway.wait_for_screen("HEADLESS-2", |s| s.at(10, 10) == Some(bar_bg())), "the new output is covered");
    sway.command("output HEADLESS-2 disable");
    assert!(l.wait_for("HEADLESS-2 gone", DELAY), "{:?}", l.log());
    sway.command("output HEADLESS-2 enable");
    assert!(l.wait_for_count("covering HEADLESS-2", 2, DELAY), "{:?}", l.log());
    assert!(sway.wait_for_screen("HEADLESS-2", |s| s.at(10, 10) == Some(bar_bg())));
    assert!(l.alive(), "no protocol error (duplicate_output) ended the locker");
    assert!(!sway.log().contains("session lock abandoned"));
}

#[test]
#[ignore = "headless sway and grim (nix develop, --features fake-auth)"]
fn a_dead_child_gives_way_to_the_spare_and_the_lock_holds() {
    let sway = Sway::start_logged("lock-spare", 1);
    let l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    let children = l.children();
    assert_eq!(children.len(), 2);
    kill_child(l.pid(), children[0]);
    assert!(l.wait_for("the spare takes over", DELAY), "{:?}", l.log());
    kill_child(l.pid(), children[1]);
    assert!(l.wait_for("no child left", DELAY), "{:?}", l.log());
    assert!(l.alive());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(10, 10) == Some(bar_bg())), "still locked, still drawn");
}

#[test]
#[ignore = "headless sway and grim (nix develop, --features fake-auth)"]
fn the_clock_shows_on_every_output_and_the_field_on_the_first() {
    let sway = Sway::start_logged("lock-screen", 2);
    let l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    let r = Roles::default();
    // The field is on the first output the locker covered; sway announces them in its own order
    // (HEADLESS-2 first), so read it from the log rather than assume.
    let first = l.log().iter().find_map(|line| line.split("covering ").nth(1).map(str::to_owned)).expect("an output was covered");
    for out in ["HEADLESS-1", "HEADLESS-2"] {
        let field = out == first;
        assert!(sway.wait_for_screen(out, |s| count(s, rgb(r.fg)) > 200), "{out}: no clock");
        let shot = sway.screenshot(out).unwrap();
        assert!(count(&shot, rgb(r.fg_dim)) > 20, "{out}: no date");
        assert_eq!(count(&shot, rgb(r.popup_bg)) > 0, field, "{out}: the field is on {first} only");
    }
}

#[test]
#[ignore = "headless sway (nix develop, --features fake-auth)"]
fn idle_locked_it_does_not_wake() {
    let sway = Sway::start_logged("lock-rest", 1);
    let l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    std::thread::sleep(Duration::from_secs(1));
    away_from_the_minute();
    let children = l.children();
    let child_wakeups = |pid: i32| switches(&fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default());
    let (w0, t0) = (l.wakeups(), l.cpu_ticks());
    let c0: Vec<u64> = children.iter().map(|p| child_wakeups(*p)).collect();
    std::thread::sleep(Duration::from_secs(5));
    let (w, t) = (l.wakeups() - w0, l.cpu_ticks() - t0);
    assert_eq!(w, 0, "the locker woke {w} times in 5 s at rest");
    assert_no_spin(t, Duration::from_secs(5), "the locker");
    for (pid, before) in children.iter().zip(c0) {
        assert_eq!(child_wakeups(*pid) - before, 0, "child {pid} woke at rest");
    }
}

/// Waits until the local second is in 52..=55: a locker started now sees the minute turn in a few
/// seconds.
fn just_before_the_minute() {
    while !(52..=55).contains(&alpheus_common::local_time::clock::LocalTime::now().0.second) {
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Every pixel of two screenshots is the same.
fn same(a: &Ppm, b: &Ppm) -> bool {
    a.width == b.width && a.height == b.height && (0..a.height).all(|y| (0..a.width).all(|x| a.at(x, y) == b.at(x, y)))
}

#[test]
#[ignore = "headless sway and grim (nix develop, --features fake-auth)"]
fn the_clock_turns_with_the_minute() {
    let sway = Sway::start_logged("lock-minute", 1);
    just_before_the_minute();
    let l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    let fg = rgb(Roles::default().fg);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| count(s, fg) > 200), "no clock");
    let before = sway.screenshot("HEADLESS-1").unwrap();
    // Whatever side of the turn the screenshot fell on, the screen differs within a minute.
    let turned = wait_until(|| sway.screenshot("HEADLESS-1").is_some_and(|s| !same(&s, &before)), Duration::from_secs(70));
    assert!(turned, "the clock still shows the old minute");
}

#[test]
#[ignore = "headless sway and grim (nix develop, --features fake-auth)"]
fn the_field_follows_when_its_output_goes() {
    let sway = Sway::start_logged("lock-field-moves", 2);
    let l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    let first = l.log().iter().find_map(|line| line.split("covering ").nth(1).map(str::to_owned)).expect("an output was covered");
    let other = if first == "HEADLESS-1" { "HEADLESS-2" } else { "HEADLESS-1" };
    let field = rgb(Roles::default().popup_bg);
    assert!(sway.wait_for_screen(&first, |s| count(s, field) > 0), "the field starts on {first}");
    assert!(sway.wait_for_screen(other, |s| count(s, field) == 0), "none on {other}");
    sway.command(&format!("output {first} disable"));
    assert!(l.wait_for(&format!("{first} gone"), DELAY), "{:?}", l.log());
    assert!(sway.wait_for_screen(other, |s| count(s, field) > 0), "the field did not move to {other}");
    assert!(l.alive());
}

/// The bounding box (x0, y0, x1, y1) of the pixels that are not `bar_bg`.
fn ink_box(shot: &Ppm) -> Option<(u32, u32, u32, u32)> {
    let bg = bar_bg();
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for y in 0..shot.height {
        for x in 0..shot.width {
            if shot.at(x, y) != Some(bg) {
                found = Some(match found {
                    None => (x, y, x, y),
                    Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x), d.max(y)),
                });
            }
        }
    }
    found
}

#[test]
#[ignore = "headless sway and grim (nix develop, --features fake-auth)"]
fn the_content_is_centred() {
    let (sway, l) = locked("lock-centred", 1);
    let r = Roles::default();
    assert!(sway.wait_for_screen("HEADLESS-1", |s| count(s, rgb(r.fg)) > 200), "no clock: {:?}", l.log());
    let shot = sway.screenshot("HEADLESS-1").unwrap();
    let (x0, y0, x1, y1) = ink_box(&shot).expect("some ink");
    let cx = u32::midpoint(x0, x1);
    assert!(cx.abs_diff(shot.width / 2) <= 2, "ink box {x0},{y0}..{x1},{y1} is not centred across");
    // Down: the field's solid popup_bg rectangle sits at the box's top plus the stack's field_y. The box
    // is 438x295 and field_y 187 at the default fonts (hard-coded as the scale-2 test hard-codes its
    // sizes); the box's last row, Caps Lock, is empty, so the ink alone is not centred.
    let field = rgb(r.popup_bg);
    let top = (0..shot.height).find(|&y| (0..shot.width).any(|x| shot.at(x, y) == Some(field))).expect("the field");
    let want = (720 - 295) / 2 + 187;
    assert!(top.abs_diff(want) <= 2, "the field starts at y {top}, not {want}: the content is not centred down");
}

#[test]
#[ignore = "headless sway and grim (nix develop, --features fake-auth)"]
fn the_content_is_whole_at_scale_2() {
    let sway = Sway::start_logged("lock-scale2", 1);
    sway.command("output HEADLESS-1 scale 2");
    let l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    let r = Roles::default();
    assert!(sway.wait_for_screen("HEADLESS-1", |s| count(s, rgb(r.fg)) > 800), "no clock at scale 2: {:?}", l.log());
    let shot = sway.screenshot("HEADLESS-1").unwrap();
    let (x0, y0, x1, y1) = ink_box(&shot).expect("some ink");
    // The content box is 876x588 physical, centred: its edge is 2 px or more from the ink.
    let (bx0, by0) = ((shot.width - 876) / 2, (shot.height - 588) / 2);
    assert!(x0 > bx0 && y0 > by0 && x1 < bx0 + 875 && y1 < by0 + 587, "ink {x0},{y0}..{x1},{y1} touches the box at {bx0},{by0}");
    for (x, y) in [(0, 0), (shot.width - 1, 0), (0, shot.height - 1), (shot.width - 1, shot.height - 1)] {
        assert_eq!(shot.at(x, y), Some(bar_bg()), "corner {x},{y}");
    }
}

#[test]
#[ignore = "headless sway and grim (nix develop, --features fake-auth)"]
fn a_tiny_output_is_covered_and_the_locker_lives() {
    let sway = Sway::start_logged("lock-tiny", 1);
    sway.command("output HEADLESS-1 mode 400x300");
    let mut l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    let covered =
        |s: &Ppm| s.width == 400 && s.height == 300 && [(0, 0), (399, 299)].iter().all(|&(x, y)| s.at(x, y).is_some_and(|p| !red(Some(p))));
    assert!(sway.wait_for_screen("HEADLESS-1", covered), "not covered: {:?}", l.log());
    // The content box (438 px wide at the default fonts) is wider than the output: it starts at the
    // left edge, never off it, so its first ink is a text margin (13 px) in, not cut at 0.
    let shot = sway.screenshot("HEADLESS-1").unwrap();
    let (x0, _, _, _) = ink_box(&shot).expect("some ink");
    assert!(x0 >= 8, "ink starts at {x0}: the content went off the left edge");
    std::thread::sleep(Duration::from_secs(2));
    assert!(l.alive(), "{:?}", l.log());
    type_and_enter(&sway, FAKE_PASSWORD);
    assert_eq!(l.exit(DELAY), Some(0), "{:?}", l.log());
}

#[test]
#[ignore = "headless sway, wtype and grim (nix develop, --features fake-auth)"]
fn a_click_on_the_clock_keeps_typing_in_the_field() {
    let (sway, mut l) = locked("lock-click", 1);
    let r = Roles::default();
    assert!(sway.wait_for_screen("HEADLESS-1", |s| count(s, rgb(r.fg)) > 200), "no clock: {:?}", l.log());
    sway.click(640, 300, "button1");
    type_and_enter(&sway, WRONG_PASSWORD);
    assert!(l.wait_for("authentication failed", DELAY), "{:?}", l.log());
    type_and_enter(&sway, FAKE_PASSWORD);
    assert_eq!(l.exit(DELAY), Some(0), "{:?}", l.log());
}

/// The vertical runs of rows holding `colour` (first row, last row), top to bottom; rows less than
/// a text line apart are one run (a descender leaves a gap).
fn runs(shot: &Ppm, colour: [u8; 3]) -> Vec<(u32, u32)> {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for y in 0..shot.height {
        if (0..shot.width).any(|x| shot.at(x, y) == Some(colour)) {
            match runs.last_mut() {
                Some(r) if y - r.1 <= 8 => r.1 = y,
                _ => runs.push((y, y)),
            }
        }
    }
    runs
}

/// With `ALPHEUS_LOCK_SHOT_DIR` set, keeps a PNG of `output` there (the report's screenshot).
fn keep_shot(sway: &Sway, output: &str, name: &str) {
    let Some(dir) = std::env::var_os("ALPHEUS_LOCK_SHOT_DIR") else { return };
    let path = std::path::Path::new(&dir).join(name);
    let status = Command::new("grim")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .args(["-t", "png", "-o", output])
        .arg(&path)
        .status();
    assert!(status.is_ok_and(|s| s.success()), "grim could not save {name}");
}

const WRONG_PASSWORD: &str = "plover-wrong-17";

fn locked(name: &str, outputs: u32) -> (Sway, Locker) {
    let sway = Sway::start_logged(name, outputs);
    let l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    (sway, l)
}

fn no_attempt_within(l: &Locker, d: Duration) -> bool {
    std::thread::sleep(d);
    l.count("checking a password") == 0
}

#[test]
#[ignore = "headless sway, wtype and grim (nix develop, --features fake-auth)"]
fn the_right_password_unlocks_and_the_locker_exits_0() {
    let (sway, mut l) = locked("lock-right", 1);
    let children = l.children();
    type_and_enter(&sway, FAKE_PASSWORD);
    assert_eq!(l.exit(DELAY), Some(0), "{:?}", l.log());
    assert!(l.log().iter().any(|x| x.ends_with("unlocked")), "{:?}", l.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(10, 10) != Some(bar_bg())), "the desktop is back");
    for pid in children {
        assert!(wait_until(|| !process_alive(pid), Duration::from_secs(3)), "child {pid} outlived the lock");
    }
    let again = start_locker(&sway);
    assert!(again.wait_for("session locked", DELAY), "the session was unlocked, so it locks again: {:?}", again.log());
}

#[test]
#[ignore = "headless sway, wtype and grim (nix develop, --features fake-auth)"]
fn a_wrong_password_says_so_and_stays_locked() {
    let (sway, l) = locked("lock-wrong", 1);
    let r = Roles::default();
    type_and_enter(&sway, WRONG_PASSWORD);
    assert!(l.wait_for("authentication failed", DELAY), "{:?}", l.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| count(s, rgb(r.error)) > 20), "\"Wrong password\" in error");
    let shot = sway.screenshot("HEADLESS-1").unwrap();
    assert_eq!(runs(&shot, rgb(r.error)).len(), 1, "the message alone: no second line under the field");
    std::thread::sleep(Duration::from_secs(3));
    let shot = sway.screenshot("HEADLESS-1").unwrap();
    assert_eq!(count(&shot, rgb(r.error)), 0, "the message went after 2 s");
    assert!(l.alive() && !l.log().iter().any(|x| x.ends_with("unlocked")), "still locked");
}

#[test]
#[ignore = "headless sway and wtype (nix develop, --features fake-auth)"]
fn the_password_never_reaches_the_log() {
    // Every line is one of the locker's own messages: a line carrying typed text (a key, a
    // character, a length) is none of them.
    const KNOWN: [&str; 9] = [
        "authentication ",
        "session locked",
        "covering ",
        "painted ",
        "checking a password",
        "unlocked",
        "the field is on ",
        "hardening: ",
        "lock file: ",
    ];

    let (sway, mut l) = locked("lock-log", 1);
    type_and_enter(&sway, WRONG_PASSWORD);
    assert!(l.wait_for("authentication failed", DELAY));
    type_and_enter(&sway, FAKE_PASSWORD);
    assert_eq!(l.exit(DELAY), Some(0));
    for line in l.log() {
        let message = line.strip_prefix("alpheus-lock: ").unwrap_or(&line);
        assert!(KNOWN.iter().any(|k| message.starts_with(k)), "an unexpected log line: {line:?}");
        for secret in [FAKE_PASSWORD, WRONG_PASSWORD, "plover", "Xyzzy", "wrong-17"] {
            assert!(!line.contains(secret), "{secret:?} in {line:?}");
        }
    }
}

#[test]
#[ignore = "headless sway and wtype (nix develop, --features fake-auth)"]
fn escape_and_ctrl_u_clear_the_field() {
    let (sway, l) = locked("lock-clear", 1);
    assert!(wtype(&sway, &["-s", "500", "abc", "-k", "Escape", "-k", "Return"]).success());
    assert!(no_attempt_within(&l, Duration::from_secs(1)), "Escape cleared: an empty Enter submits nothing");
    assert!(wtype(&sway, &["-s", "500", "abc", "-M", "ctrl", "u", "-m", "ctrl", "-k", "Return"]).success());
    assert!(no_attempt_within(&l, Duration::from_secs(1)), "Ctrl+U cleared too");
}

#[test]
#[ignore = "headless sway and wtype (nix develop, --features fake-auth)"]
fn only_backspace_repeats() {
    let (sway, mut l) = locked("lock-repeat", 1);
    // Four letters, then Backspace held 3 s: the press takes one, the repeats the rest (this sway
    // repeats well under 25/s, so few letters and a long hold).
    assert!(wtype(&sway, &["-s", "500", "abcd", "-P", "BackSpace", "-s", "3000", "-p", "BackSpace", "-k", "Return"]).success());
    assert!(no_attempt_within(&l, Duration::from_secs(1)), "Backspace repeated down to empty");
    // The right password with its last key held 1.5 s: one "2", not a repeat.
    let head = &FAKE_PASSWORD[..FAKE_PASSWORD.len() - 1];
    assert!(wtype(&sway, &["-s", "500", head, "-P", "2", "-s", "1500", "-p", "2", "-k", "Return"]).success());
    assert_eq!(l.exit(DELAY), Some(0), "a held character did not repeat: {:?}", l.log());
}

#[test]
#[ignore = "headless sway and wtype (nix develop, --features fake-auth)"]
fn typing_survives_a_new_keyboard() {
    let (sway, mut l) = locked("lock-keyboards", 1);
    let (head, tail) = FAKE_PASSWORD.split_at(7);
    assert!(wtype(&sway, &["-s", "500", head]).success()); // its virtual keyboard goes when wtype exits
    std::thread::sleep(Duration::from_millis(500));
    assert!(l.alive(), "a keyboard going did not end the locker");
    type_and_enter(&sway, tail); // a new keyboard
    assert_eq!(l.exit(DELAY), Some(0), "{:?}", l.log());
}

/// sway hands the keyboard to the first lock surface only (no `focus output`, before or after the
/// lock, moves it: Review Focus 5 found it false), so the entered surface is always the field's
/// default and `enter` cannot be told apart from the default headlessly. This pins what can be: after
/// the first output went and came back, the field and the keyboard are together on the first one.
#[test]
#[ignore = "headless sway, wtype and grim (nix develop, --features fake-auth)"]
fn the_field_and_the_keyboard_stay_together_across_a_hotplug() {
    let sway = Sway::start_logged("lock-focus", 2);
    let l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    sway.command("output HEADLESS-2 disable");
    assert!(l.wait_for("HEADLESS-2 gone", DELAY), "{:?}", l.log());
    sway.command("output HEADLESS-2 enable");
    assert!(l.wait_for_count("covering HEADLESS-2", 2, DELAY), "{:?}", l.log());
    assert!(wtype(&sway, &["-s", "500", "abc"]).success());
    let r = Roles::default();
    let dots = rgb(r.fg);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| count(s, rgb(r.popup_bg)) > 0 && count(s, dots) > 200), "field and dots on HEADLESS-1");
    assert!(sway.wait_for_screen("HEADLESS-2", |s| count(s, rgb(r.popup_bg)) == 0), "none on HEADLESS-2");
    assert!(l.alive());
}

#[test]
#[ignore = "headless sway and wtype (nix develop, --features fake-auth)"]
fn the_spare_answers_after_the_child_dies() {
    let (sway, mut l) = locked("lock-spare-answers", 1);
    let children = l.children();
    kill_child(l.pid(), children[0]);
    assert!(l.wait_for("the spare takes over", DELAY), "{:?}", l.log());
    type_and_enter(&sway, FAKE_PASSWORD);
    assert_eq!(l.exit(DELAY), Some(0), "{:?}", l.log());
}

#[test]
#[ignore = "headless sway, wtype and grim (nix develop, --features fake-auth)"]
fn with_no_child_left_nothing_unlocks() {
    let (sway, l) = locked("lock-no-child", 1);
    for pid in l.children() {
        kill_child(l.pid(), pid);
    }
    assert!(l.wait_for("no child left", DELAY), "{:?}", l.log());
    type_and_enter(&sway, FAKE_PASSWORD);
    std::thread::sleep(Duration::from_secs(2));
    assert!(l.alive() && !l.log().iter().any(|x| x.ends_with("unlocked")), "nothing unlocks without a child: {:?}", l.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(10, 10) == Some(bar_bg())), "still locked");
}

/// Mae, 2026-10-09: the password was right, the account is refused: stay locked, say so, and show
/// the system's own message under the field (in `error`); neither the password nor that message
/// ever reaches the log.
#[test]
#[ignore = "headless sway, wtype and grim (nix develop, --features fake-auth)"]
fn a_refused_account_stays_locked_and_shows_the_systems_message() {
    use alpheus_lock::fake::{FAKE_EXPIRED, FAKE_EXPIRED_MESSAGE};
    let (sway, l) = locked("lock-expired", 1);
    let r = Roles::default();
    type_and_enter(&sway, FAKE_EXPIRED);
    assert!(l.wait_for("authentication refused the account", DELAY), "{:?}", l.log());
    // Two lines in error: "Account refused by the system" in the field's box, the message under it.
    let ok = sway.wait_for_screen("HEADLESS-1", |s| runs(s, rgb(r.error)).len() == 2);
    keep_shot(&sway, "HEADLESS-1", "account-refused.png");
    let shot = sway.screenshot("HEADLESS-1").unwrap();
    let found = runs(&shot, rgb(r.error));
    assert!(ok && found.len() == 2, "the message and its detail: {found:?}");
    assert!(found[1].0 > found[0].1, "the detail is under the field's message: {found:?}");
    // Mae, 2026-10-10: no timer, both stay until a key press.
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(runs(&sway.screenshot("HEADLESS-1").unwrap(), rgb(r.error)).len(), 2, "still there after 3 s");
    assert!(wtype(&sway, &["-s", "500", "a"]).success());
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| count(s, rgb(r.error)) == 0 && count(s, rgb(r.fg)) > 500),
        "a key clears both and is typed"
    );
    // Emptied again, the refusal does not come back: the key really ended it.
    assert!(wtype(&sway, &["-s", "500", "-k", "Escape"]).success());
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(count(&sway.screenshot("HEADLESS-1").unwrap(), rgb(r.error)), 0, "gone for good");
    assert!(l.alive() && !l.log().iter().any(|x| x.ends_with("unlocked")), "still locked: {:?}", l.log());
    for line in l.log() {
        for secret in [FAKE_EXPIRED, "plover", "Expired", FAKE_EXPIRED_MESSAGE, "expired", "administrator"] {
            assert!(!line.contains(secret), "{secret:?} in {line:?}");
        }
    }
    // Still a working lock: the right password unlocks it.
    type_and_enter(&sway, FAKE_PASSWORD);
    let mut l = l;
    assert_eq!(l.exit(DELAY), Some(0), "{:?}", l.log());
}

fn locked_with_deadline(name: &str, ms: u64) -> (Sway, Locker) {
    let sway = Sway::start_logged(name, 1);
    let l = start_locker_with(&sway, &LockerOptions { deadline_ms: Some(ms), ..Default::default() });
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    (sway, l)
}

/// Mae, 2026-10-09: a check that hangs is killed (SIGKILL), the spare takes over, the session stays
/// locked, and the field is idle again for the next attempt. The deadline is shortened in the fake
/// binary only (production's is 30 s: guardrail `the_short_deadline_is_a_test_build_only`).
#[test]
#[ignore = "headless sway, wtype and grim (nix develop, --features fake-auth)"]
fn a_hung_check_is_killed_and_the_spare_takes_over() {
    use alpheus_lock::fake::FAKE_HANG;
    let (sway, mut l) = locked_with_deadline("lock-hang", 1500);
    let children = l.children();
    type_and_enter(&sway, FAKE_HANG);
    assert!(l.wait_for("checking a password", DELAY), "{:?}", l.log());
    let r = Roles::default();
    // The dim lines: the date, and "checking…" in the field while the check hangs.
    assert!(sway.wait_for_screen("HEADLESS-1", |s| runs(s, rgb(r.fg_dim)).len() == 2), "the field says it is checking");
    assert!(l.wait_for("authentication check timed out: the spare takes over", DELAY), "{:?}", l.log());
    assert!(wait_until(|| !process_alive(children[0]), Duration::from_secs(3)), "the hung child was killed and reaped");
    assert!(process_alive(children[1]), "the spare is alive");
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| runs(s, rgb(r.fg_dim)).len() == 1 && count(s, rgb(r.error)) == 0),
        "the field is idle again"
    );
    assert!(l.alive() && !l.log().iter().any(|x| x.ends_with("unlocked")), "no unlock on a deadline: {:?}", l.log());
    // The spare answers the next attempt.
    type_and_enter(&sway, FAKE_PASSWORD);
    assert_eq!(l.exit(DELAY), Some(0), "{:?}", l.log());
}

#[test]
#[ignore = "headless sway, wtype and grim (nix develop, --features fake-auth)"]
fn a_second_hung_check_leaves_no_child_and_says_unavailable_and_stays_locked() {
    use alpheus_lock::fake::FAKE_HANG;
    let (sway, l) = locked_with_deadline("lock-hang-last", 1500);
    let children = l.children();
    type_and_enter(&sway, FAKE_HANG);
    assert!(l.wait_for("authentication check timed out: the spare takes over", DELAY), "{:?}", l.log());
    type_and_enter(&sway, FAKE_HANG);
    assert!(l.wait_for("authentication check timed out: no child left", DELAY), "{:?}", l.log());
    for pid in &children {
        assert!(wait_until(|| !process_alive(*pid), Duration::from_secs(3)), "child {pid} was killed");
    }
    let r = Roles::default();
    assert!(sway.wait_for_screen("HEADLESS-1", |s| count(s, rgb(r.error)) > 20), "\"Authentication unavailable\" in error");
    type_and_enter(&sway, FAKE_PASSWORD);
    std::thread::sleep(Duration::from_secs(2));
    assert!(l.alive() && !l.log().iter().any(|x| x.ends_with("unlocked")), "nothing unlocks without a child: {:?}", l.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(10, 10) == Some(bar_bg())), "still locked");
}

/// The kill helper signals a child of the expected parent...
#[test]
fn kill_child_kills_a_child_of_the_expected_parent() {
    let mut sleeper = Command::new("sleep").arg("60").stdout(Stdio::null()).spawn().unwrap();
    kill_child(std::process::id() as i32, sleeper.id() as i32);
    assert!(!sleeper.wait().unwrap().success(), "the child was killed");
}

/// ...and refuses any other, whoever the log claims it belongs to. The process it is aimed at is a
/// harmless child of this test, so a helper that stopped checking would kill it and fail here.
#[test]
fn kill_child_refuses_a_process_of_another_parent() {
    let mut sleeper = Command::new("sleep").arg("60").stdout(Stdio::null()).spawn().unwrap();
    let wrong_parent = std::process::id() as i32 + 1;
    let refused = std::panic::catch_unwind(|| kill_child(wrong_parent, sleeper.id() as i32));
    let alive = sleeper.try_wait().unwrap().is_none();
    sleeper.kill().unwrap();
    sleeper.wait().unwrap();
    assert!(refused.is_err(), "the helper panicked");
    assert!(alive, "and signalled nothing");
}

/// The log read right after `exit` holds the process's last lines: a grandchild keeping the pipe
/// open for a moment stands for the reader thread lagging behind a process that already exited.
#[test]
fn exit_returns_once_the_last_lines_are_in_the_log() {
    let child = Command::new("sh").args(["-c", "(sleep 0.3; echo last >&2) & exit 0"]).stderr(Stdio::piped()).spawn().unwrap();
    let mut l = Locker::from_child(child);
    assert_eq!(l.exit(Duration::from_secs(3)), Some(0));
    assert_eq!(l.log(), ["last"]);
}

/// The website's picture of the lock (`site/images/lock.png`), Ink dark at scale 2, four characters
/// typed and never sent: the whole output written to `$ALPHEUS_SITE_SHOTS` (an absolute folder of the
/// caller's), cropped by hand afterwards. Without that variable the test does nothing: a tool for the
/// site, as the daemon's `site_shots` (crates/shell/alpheus-daemon/tests/headless_session/site_shots.rs).
#[test]
#[ignore = "headless sway, grim and wtype (nix develop, --features fake-auth); a tool for the site"]
fn site_shot_of_the_lock() {
    let Some(dir) = std::env::var_os("ALPHEUS_SITE_SHOTS").map(std::path::PathBuf::from).filter(|d| d.is_absolute()) else {
        eprintln!("site_shot_of_the_lock: ALPHEUS_SITE_SHOTS is not an absolute folder, skipped");
        return;
    };
    fs::create_dir_all(&dir).unwrap();
    let sway = Sway::start_logged("site-lock", 1);
    sway.command("output HEADLESS-1 resolution 2560x1440 scale 2");
    let config = sway.runtime.join("config/alpheus");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("theme.toml"), "theme = \"ink\"\nmode = \"dark\"\n").unwrap();
    std::thread::sleep(Duration::from_millis(800));
    let l = start_locker(&sway);
    assert!(l.wait_for("session locked", DELAY), "{:?}", l.log());
    let typing = wtype_spawn(&sway, &["-s", "300", "abcd", "-s", "8000"]);
    std::thread::sleep(Duration::from_millis(2000));
    let to = dir.join("lock.png");
    let status = Command::new("grim")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .args(["-t", "png", "-o", "HEADLESS-1"])
        .arg(&to)
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "grim wrote the lock");
    drop(typing);
}
