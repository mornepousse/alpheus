//! Tests of the keyboard backlight's reader, on fake directories.

use crate::radios::kbd_backlight::reread::{KbdReread, reread};
use crate::radios::kbd_backlight::*;
use crate::radios::sysfs::MAX_ENTRIES;
use std::fs;
use std::path::{Path, PathBuf};

/// A fresh fake LED directory (never /sys).
fn tree(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alpheus-{}-leds-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn fake(root: &Path, name: &str, brightness: &str, max: &str) {
    let d = root.join(name);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("brightness"), brightness).unwrap();
    fs::write(d.join("max_brightness"), max).unwrap();
}

fn kbd(level: u8, max: u8) -> Kbd {
    Kbd { device: "tpacpi::kbd_backlight".into(), level, max }
}

#[test]
fn kbd_backlight_row_hidden_without_a_led() {
    let root = tree("none");
    assert_eq!(find(&root), None, "an empty directory");
    assert_eq!(find(&root.join("missing")), None, "no directory");
    fake(&root, "input0::capslock", "0\n", "1\n");
    assert_eq!(find(&root), None, "a capslock LED is no keyboard backlight");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn kbd_backlight_reads_level_and_max() {
    let root = tree("read");
    fake(&root, "input0::capslock", "1\n", "1\n");
    fake(&root, "tpacpi::kbd_backlight", "1\n", "2\n");
    assert_eq!(find(&root), Some(Kbd { device: "tpacpi::kbd_backlight".into(), level: 1, max: 2 }));
    fake(&root, "asus::kbd_backlight", "3\n", "3\n");
    assert_eq!(find(&root).map(|k| k.device), Some("asus::kbd_backlight".into()), "two matches: the first sorted");
    let _ = fs::remove_dir_all(&root);
    for (case, max) in [("zero", "0\n"), ("huge", "256\n"), ("words", "lots\n")] {
        let root = tree(case);
        fake(&root, "tpacpi::kbd_backlight", "1\n", max);
        assert_eq!(find(&root), None, "max {max:?}");
        let _ = fs::remove_dir_all(&root);
    }
    let root = tree("fifo");
    let d = root.join("tpacpi::kbd_backlight");
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("max_brightness"), "2\n").unwrap();
    let path = std::ffi::CString::new(d.join("brightness").into_os_string().into_encoded_bytes()).unwrap();
    // SAFETY: a valid NUL-terminated path; mkfifo only creates the node.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    assert_eq!(find(&root), None, "a FIFO is refused, never read (it would block)");
    let _ = fs::remove_dir_all(&root);
    let root = tree("above");
    fake(&root, "tpacpi::kbd_backlight", "9\n", "2\n");
    assert_eq!(find(&root), Some(kbd(2, 2)), "a level above max counts as max");
    let _ = fs::remove_dir_all(&root);
}

/// The cap counts keyboard LEDs, not every LED: on a machine with many LEDs (a USB hub's, a
/// keyboard's per-key ones) the keyboard backlight listed late by `read_dir` is still found.
#[test]
fn kbd_backlight_found_past_many_other_leds() {
    let root = tree("many");
    for n in 0..3 * MAX_ENTRIES {
        fs::create_dir_all(root.join(format!("input{n}::capslock"))).unwrap();
    }
    let position = |name: &str| fs::read_dir(&root).unwrap().position(|e| e.unwrap().file_name().to_str() == Some(name)).unwrap();
    // `read_dir` order is the filesystem's (creation, hash): a name it lists past the cap.
    let late = (0..64)
        .map(|i| format!("led{i}::kbd_backlight"))
        .find(|name| {
            fake(&root, name, "1\n", "2\n");
            let late = position(name) >= MAX_ENTRIES;
            if !late {
                fs::remove_dir_all(root.join(name)).unwrap();
            }
            late
        })
        .expect("a keyboard LED listed past the first MAX_ENTRIES entries");
    assert_eq!(find(&root).map(|k| k.device), Some(late));
    let _ = fs::remove_dir_all(&root);
}

/// One failed read is not a device gone.
#[test]
fn kbd_backlight_reread_tells_gone_from_unreadable() {
    let root = tree("reread");
    let name = "tpacpi::kbd_backlight";
    fake(&root, name, "1\n", "2\n");
    assert_eq!(reread(&root, name), KbdReread::Level(1));
    fs::write(root.join(name).join("brightness"), "").unwrap();
    assert_eq!(reread(&root, name), KbdReread::Unreadable, "a file that does not read as a level");
    fs::remove_file(root.join(name).join("max_brightness")).unwrap();
    assert_eq!(reread(&root, name), KbdReread::Unreadable, "a file missing for now");
    fs::remove_dir_all(root.join(name)).unwrap();
    assert_eq!(reread(&root, name), KbdReread::Gone, "the device's directory went");
    assert_eq!(reread(&root, ""), KbdReread::Gone, "no device shown");
    assert_eq!(reread(&root, ".."), KbdReread::Gone, "never a path");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn kbd_backlight_steps_by_level_or_by_percent() {
    assert_eq!(kbd(1, 2).stepped(true, 5), 2, "one level at a time on a small max");
    assert_eq!(kbd(2, 2).stepped(true, 5), 2, "clamped to max");
    assert_eq!(kbd(0, 2).stepped(false, 5), 0, "clamped to 0");
    assert_eq!(kbd(1, 2).stepped(false, 5), 0);
    assert_eq!(kbd(10, 10).stepped(false, 25), 9, "max 10 still steps by one level");
    assert_eq!(kbd(100, 255).stepped(true, 5), 113, "5 % of 255: 13");
    assert_eq!(kbd(100, 255).stepped(false, 5), 87);
    assert_eq!(kbd(250, 255).stepped(true, 5), 255);
    assert_eq!(kbd(5, 20).stepped(true, 1), 6, "at least one level");
    assert_eq!(kbd(0, 2).nearest(50), 1);
    assert_eq!(kbd(0, 2).nearest(100), 2);
    assert_eq!(kbd(0, 2).nearest(4), 0);
    assert_eq!(kbd(0, 255).nearest(200), 255, "never above max");
    assert_eq!(kbd(1, 2).percent(), 50);
    assert_eq!(kbd(1, 3).percent(), 33);
    assert_eq!(kbd(2, 3).percent(), 67);
    assert_eq!(kbd(9, 2).percent(), 100, "never above 100");
    assert_eq!(Kbd { max: 0, ..kbd(0, 0) }.percent(), 0, "a zero max never divides");
}

#[test]
fn kbd_backlight_cycles_and_allows_zero() {
    assert_eq!(kbd(0, 2).cycled(), 1);
    assert_eq!(kbd(1, 2).cycled(), 2);
    assert_eq!(kbd(2, 2).cycled(), 0, "max wraps to 0: an unlit keyboard");
    assert_eq!(kbd(9, 2).cycled(), 0, "above max wraps too");
}
