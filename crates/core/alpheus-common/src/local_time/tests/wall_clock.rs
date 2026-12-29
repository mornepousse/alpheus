//! Tests of the wall clock's seconds, the next local time and the `HH:MM` form.

use crate::local_time::wall_clock::*;

fn now() -> i64 {
    unix_secs() as i64
}

#[test]
fn unix_secs_reads_the_wall_clock() {
    // 2024-01-01 and 2100-01-01: the clock is neither unset nor absurd.
    let t = unix_secs();
    assert!((1_704_067_200..4_102_444_800).contains(&t), "{t}");
}

/// `(hour, minute, second)` the local clock reads at `t`.
fn local(t: i64) -> (u32, u32, u32) {
    // SAFETY: tm is a plain C struct, valid when zero-filled; localtime_r keeps no pointer.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: `t` and `tm` live for the duration of the call.
    assert!(!unsafe { libc::localtime_r(&t, &mut tm) }.is_null());
    (tm.tm_hour as u32, tm.tm_min as u32, tm.tm_sec as u32)
}

/// Holds in any time zone: the result is ahead, within a day (and an hour of DST), and reads
/// the asked time; one minute ahead of now is at most two minutes away, one behind is
/// tomorrow's.
#[test]
fn next_local_is_ahead_and_reads_that_local_time() {
    let now = now();
    let (h, m, _) = local(now);
    let minute_of_day = h * 60 + m;
    for (delta, soon) in [(1u32, true), (1439, false)] {
        let at = (minute_of_day + delta) % 1440;
        let (th, tm) = (at / 60, at % 60);
        let r = next_local(th, tm, now).expect("a valid time");
        assert!(now < r && r <= now + 86_400 + 3_600, "{delta}: {} s ahead", r - now);
        assert_eq!(local(r), (th, tm, 0), "{delta}");
        if soon {
            assert!(r - now <= 120, "one minute ahead is soon: {} s", r - now);
        } else {
            assert!(r - now > 82_800, "one minute behind is tomorrow: {} s", r - now);
        }
    }
}

#[test]
fn local_hm_reads_what_next_local_set() {
    let now = now();
    for (h, m) in [(0, 0), (9, 30), (23, 59)] {
        let at = next_local(h, m, now).expect("a valid time");
        assert_eq!(local_hm(at), Some((h, m)));
    }
}

#[test]
fn next_local_refuses_out_of_range() {
    let now = now();
    assert_eq!(next_local(24, 0, now), None);
    assert_eq!(next_local(0, 60, now), None);
}

#[test]
fn clocks() {
    assert_eq!(parse_clock("07:30"), Some((7, 30)));
    assert_eq!(parse_clock("7:30"), Some((7, 30)));
    assert_eq!(parse_clock("23:59"), Some((23, 59)));
    assert_eq!(parse_clock("0:00"), Some((0, 0)));
    for text in ["24:00", "12:60", "1230", "12:3", "", ":30", "+1:30"] {
        assert_eq!(parse_clock(text), None, "{text:?}");
    }
}
