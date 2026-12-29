//! Tests of the card's text: wrapped by width, read up to its cap, a label without its marks.

use unicode_width::UnicodeWidthStr;

use super::super::text::*;
use super::support::{alice, field, one};
use crate::card::view::{COLUMNS, MESSAGE_ROWS};
use crate::input::field::shown::Shown;

#[test]
fn long_wide_message_wraps_in_three_rows() {
    let msg = "漢".repeat(300);
    let inner = COLUMNS as usize - 2;
    let w = wrap(&msg, inner, MESSAGE_ROWS);
    assert_eq!(w.len(), 3);
    assert!(w.iter().all(|l| l.width() <= inner));
    assert!(w[2].ends_with('…'));
    let r = one(&alice(), None, field("", Shown::Dots(0)), &msg);
    assert_eq!(r.len(), 8);
}

#[test]
fn wrap_breaks_at_spaces_and_keeps_short_text() {
    assert_eq!(wrap("aaa bbb ccc", 7, 3), ["aaa bbb", "ccc"]);
    assert_eq!(wrap("short", 40, 3), ["short"]);
    assert_eq!(wrap("", 40, 3), [""]);
    assert_eq!(wrap("abcdefgh", 3, 5), ["abc", "def", "gh"]);
}

#[test]
fn wrap_reads_only_the_first_bytes_of_a_huge_message() {
    // Three rows show; a megabyte description costs a few KB per key, and what lies past the cap is
    // never read: here only spaces come before it, so the card shows the cut mark alone.
    let msg = format!("{}late", " ".repeat(1 << 20));
    assert_eq!(wrap(&msg, 40, 3), ["…"]);
    // A cut inside a multi-byte character keeps the text whole.
    let wide = "é".repeat(MESSAGE_MAX_BYTES);
    let w = wrap(&wide, 40, 3);
    assert_eq!(w.len(), 3);
    assert!(w[2].ends_with('…'));
}

/// A wrapped password is built in rows that never regrow: a regrowth would leave an unwiped copy of
/// the fragment behind.
#[test]
fn hard_wrap_rows_are_allocated_once() {
    let secret = "correct horse battery staple";
    for row in hard_wrap(secret, 7) {
        assert!(row.capacity() >= secret.len(), "a row that can regrow");
    }
}

#[test]
fn plain_drops_mnemonic_marks_and_keeps_doubled_ones() {
    assert_eq!(plain("_OK"), "OK");
    assert_eq!(plain("Save__as _now"), "Save_as now");
    assert_eq!(plain("plain"), "plain");
}
