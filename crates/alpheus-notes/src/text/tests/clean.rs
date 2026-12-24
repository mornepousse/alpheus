//! The cleaning's tests.

use crate::text::clean::clean;

#[test]
fn clean_normalises_newlines_tabs_and_controls() {
    assert_eq!(clean("a\r\nb\rc\td\u{7}e\u{1b}"), "a\nb\nc    de");
}
