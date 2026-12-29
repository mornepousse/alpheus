//! The tests of `scan.rs`.

use crate::watch::scan::{Batch, On, ShieldScan, THEME_FILES, scan, touches_theme};
use alpheus_base::sys::inotify::event::Event;
use alpheus_base::sys::inotify::events::Events;
use alpheus_base::sys::inotify::events::HEADER;

fn no_link(_: &[u8]) -> bool {
    false
}

fn all_links(_: &[u8]) -> bool {
    true
}

/// One raw record as the kernel lays it out: the name NUL-padded to a multiple of 16.
pub(in crate::watch) fn record(wd: i32, mask: u32, name: &str) -> Vec<u8> {
    let len = if name.is_empty() { 0 } else { (name.len() / 16 + 1) * 16 };
    let mut r = Vec::new();
    r.extend_from_slice(&wd.to_ne_bytes());
    r.extend_from_slice(&mask.to_ne_bytes());
    r.extend_from_slice(&0u32.to_ne_bytes());
    r.extend_from_slice(&(len as u32).to_ne_bytes());
    r.extend_from_slice(name.as_bytes());
    r.resize(HEADER + len, 0);
    r
}

#[test]
fn records_are_parsed_and_a_truncated_tail_dropped() {
    let mut buf = record(1, libc::IN_CLOSE_WRITE, "theme.toml");
    buf.extend(record(1, libc::IN_DELETE_SELF, ""));
    buf.extend(&record(1, libc::IN_CREATE, "colors.toml")[..20]);
    let events: Vec<Event> = Events(&buf).collect();
    assert_eq!(
        events,
        [
            Event { wd: 1, mask: libc::IN_CLOSE_WRITE, name: &b"theme.toml"[..] },
            Event { wd: 1, mask: libc::IN_DELETE_SELF, name: &b""[..] }
        ]
    );
    assert_eq!(Events(&[0u8; 7]).count(), 0, "shorter than a header: nothing, no panic");
}

#[test]
fn only_the_three_theme_files_count() {
    for f in THEME_FILES {
        for mask in [libc::IN_CLOSE_WRITE, libc::IN_MOVED_TO, libc::IN_DELETE] {
            assert!(touches_theme(mask, f.as_bytes(), &no_link), "{f} {mask:#x}");
        }
    }
    for other in ["bar.toml", "launcher.toml", "theme.toml.tmp", "colors.toml~", ".theme.toml.swp", ""] {
        assert!(!touches_theme(libc::IN_CLOSE_WRITE, other.as_bytes(), &all_links), "{other}");
    }
    assert!(!touches_theme(libc::IN_CREATE | libc::IN_ISDIR, b"theme.toml", &all_links), "a directory by that name");
}

#[test]
fn a_new_regular_file_waits_for_its_close_write_but_a_new_link_counts() {
    assert!(!touches_theme(libc::IN_CREATE, b"theme.toml", &no_link), "still empty: its IN_CLOSE_WRITE follows");
    assert!(touches_theme(libc::IN_CREATE, b"theme.toml", &all_links), "ln -sf, home-manager: no IN_CLOSE_WRITE ever comes");
}

#[test]
fn a_burst_folds_into_one_batch() {
    let mut buf = Vec::new();
    for i in 0..20 {
        buf.extend(record(3, libc::IN_CLOSE_WRITE, THEME_FILES[i % 3]));
        buf.extend(record(3, libc::IN_CLOSE_WRITE, "bar.toml"));
    }
    assert_eq!(scan(&buf, Some((On::Dir(3), b"alpheus")), None, &no_link), Batch { theme: true, ..Batch::default() });
    let unrelated: Vec<u8> = (0..20).flat_map(|_| record(3, libc::IN_CLOSE_WRITE, "launcher.toml")).collect();
    assert_eq!(scan(&unrelated, Some((On::Dir(3), b"alpheus")), None, &no_link), Batch::default());
    let other_watch = record(9, libc::IN_CLOSE_WRITE, "theme.toml");
    assert_eq!(scan(&other_watch, Some((On::Dir(3), b"alpheus")), None, &no_link), Batch::default(), "another watch's record");
    assert!(scan(&record(-1, libc::IN_Q_OVERFLOW, ""), Some((On::Dir(3), b"alpheus")), None, &no_link).theme, "records lost: re-read");
}

#[test]
fn the_directory_appearing_or_going_rearms() {
    let p = On::Parent(2);
    let both = Batch { theme: true, rearm: true, ..Batch::default() };
    assert_eq!(scan(&record(2, libc::IN_CREATE | libc::IN_ISDIR, "alpheus"), Some((p, b"alpheus")), None, &no_link), both);
    assert_eq!(scan(&record(2, libc::IN_MOVED_TO | libc::IN_ISDIR, "alpheus"), Some((p, b"alpheus")), None, &no_link), both);
    assert_eq!(scan(&record(2, libc::IN_CREATE | libc::IN_ISDIR, "other"), Some((p, b"alpheus")), None, &no_link), Batch::default());
    assert_eq!(
        scan(&record(2, libc::IN_CREATE, "alpheus"), Some((p, b"alpheus")), None, &no_link),
        Batch::default(),
        "a file named alpheus"
    );
    for gone in [libc::IN_DELETE_SELF, libc::IN_MOVE_SELF, libc::IN_IGNORED] {
        assert_eq!(scan(&record(4, gone, ""), Some((On::Dir(4), b"alpheus")), None, &no_link), both, "{gone:#x}");
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` shield scan the scan takes")]
fn shield_scan<'a>(on: On) -> Option<ShieldScan<'a>> {
    Some((on, b"state", b"on"))
}

#[test]
fn the_flag_records_count_only_for_its_name() {
    for mask in [libc::IN_CREATE, libc::IN_DELETE, libc::IN_MOVED_TO, libc::IN_MOVED_FROM] {
        let r = record(5, mask, "on");
        let b = scan(&r, None, shield_scan(On::Dir(5)), &no_link);
        assert_eq!(b, Batch { shield: true, ..Batch::default() }, "{mask:#x}");
    }
    for other in ["on.tmp", "other", "", "ON"] {
        let r = record(5, libc::IN_CREATE, other);
        assert_eq!(scan(&r, None, shield_scan(On::Dir(5)), &no_link), Batch::default(), "{other}");
    }
    let dir_named_on = record(5, libc::IN_CREATE | libc::IN_ISDIR, "on");
    assert_eq!(scan(&dir_named_on, None, shield_scan(On::Dir(5)), &no_link), Batch::default());
    let other_wd = record(6, libc::IN_CREATE, "on");
    assert_eq!(scan(&other_wd, None, shield_scan(On::Dir(5)), &no_link), Batch::default());
    // Its content never matters: a write to the flag is not a trigger.
    let written = record(5, libc::IN_CLOSE_WRITE | libc::IN_MODIFY, "on");
    assert_eq!(scan(&written, None, shield_scan(On::Dir(5)), &no_link), Batch::default());
}

#[test]
fn the_flag_directory_appearing_or_going_rearms_the_shield_target_only() {
    let both = Batch { shield: true, shield_rearm: true, ..Batch::default() };
    let p = On::Parent(2);
    assert_eq!(scan(&record(2, libc::IN_CREATE | libc::IN_ISDIR, "state"), None, shield_scan(p), &no_link), both);
    assert_eq!(scan(&record(2, libc::IN_MOVED_TO | libc::IN_ISDIR, "state"), None, shield_scan(p), &no_link), both);
    assert_eq!(scan(&record(2, libc::IN_CREATE | libc::IN_ISDIR, "other"), None, shield_scan(p), &no_link), Batch::default());
    for gone in [libc::IN_DELETE_SELF, libc::IN_MOVE_SELF, libc::IN_IGNORED] {
        assert_eq!(scan(&record(4, gone, ""), None, shield_scan(On::Dir(4)), &no_link), both, "{gone:#x}");
    }
    // With both targets armed, the theme's directory going leaves the shield alone, and back.
    let theme = Some((On::Dir(3), &b"alpheus"[..]));
    let b = scan(&record(3, libc::IN_DELETE_SELF, ""), theme, shield_scan(On::Dir(4)), &no_link);
    assert_eq!(b, Batch { theme: true, rearm: true, ..Batch::default() });
    let b = scan(&record(4, libc::IN_DELETE_SELF, ""), theme, shield_scan(On::Dir(4)), &no_link);
    assert_eq!(b, both);
}

#[test]
fn an_overflow_rereads_both() {
    let r = record(-1, libc::IN_Q_OVERFLOW, "");
    let theme = Some((On::Dir(3), &b"alpheus"[..]));
    let b = scan(&r, theme, shield_scan(On::Dir(4)), &no_link);
    assert_eq!(b, Batch { theme: true, shield: true, ..Batch::default() });
    assert_eq!(scan(&r, None, None, &no_link), Batch::default(), "no target, nothing to re-read");
}
