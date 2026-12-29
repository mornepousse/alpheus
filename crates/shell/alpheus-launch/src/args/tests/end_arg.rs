//! The lengths and the times of day a timed `--dnd on` takes.

use crate::args::end_arg::{parse_clock, parse_duration};

#[test]
fn durations() {
    for (text, secs) in [("30m", 1800), ("2h", 7200), ("1h30m", 5400), ("1m", 60), ("24h", 86_400)] {
        assert_eq!(parse_duration(text), Some(secs), "{text}");
    }
    for text in ["0m", "24h1m", "90", "", "h", "1.5h", "-1h", "1m30s"] {
        assert_eq!(parse_duration(text), None, "{text:?}");
    }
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
