//! Tests of the timer's texts (`text.rs`): minutes, a clock and a length.

use crate::focus::text::{clock_text, length_text};
use alpheus_bar::launch::shutdown::minutes_text;

#[test]
fn minutes_clock_and_length_texts_read_as_written() {
    for (m, s) in [(0, "0m"), (59, "59m"), (60, "1h00"), (65, "1h05"), (1440, "24h00")] {
        assert_eq!(minutes_text(m), s);
    }
    for (c, s) in [(0, "0:00"), (5, "0:05"), (1453, "24:13"), (3723, "1:02:03")] {
        assert_eq!(clock_text(c), s);
    }
    for (ms, s) in [(1_500_000, "25 min"), (45_000, "45 s"), (90_000, "1 min 30 s")] {
        assert_eq!(length_text(ms), s);
    }
}
