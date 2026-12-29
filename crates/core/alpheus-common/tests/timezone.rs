//! A change of zone is seen by the next read of the local time.
//!
//! An integration test of its own, and the only test of its binary, on purpose: it writes `TZ`,
//! which the whole process shares. Beside the tests of `local_time::wall_clock` it moved the zone
//! between their two reads (and `set_var` is unsound while another thread reads the environment).

use alpheus_common::local_time::clock::{LocalTime, utc_offset_minutes};

#[test]
fn tzset_called_again_on_each_read() {
    // Fixed offsets ("FOO-3" = UTC+3, without a ":") rather than zone names ("Europe/Paris"): no
    // tzdata base needed, so the test holds in a sandbox or a CI without /usr/share/zoneinfo.
    // SAFETY: the only test of this binary; no other thread touches the environment.
    unsafe { std::env::set_var("TZ", "FOO-3") }; // UTC+3
    let h1 = LocalTime::from_epoch(1_700_000_000);
    // SAFETY: same.
    unsafe { std::env::set_var("TZ", "BAR2") }; // UTC-2
    let h2 = LocalTime::from_epoch(1_700_000_000);
    assert_eq!(utc_offset_minutes(1_700_000_000), -120, "the offset follows the zone, in minutes east");
    // SAFETY: same.
    unsafe { std::env::set_var("TZ", "FOO-3") };
    assert_eq!(utc_offset_minutes(1_700_000_000), 180);
    assert_ne!(h1.hour, h2.hour, "the timezone changes: without tzset(), the second read would keep the first timezone");
}
