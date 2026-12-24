//! The notes files' names' tests.

use crate::tabs::files::file_of;

#[test]
fn nine_files_and_no_tenth() {
    assert_eq!(file_of(1), Some("notes.txt"));
    assert_eq!(file_of(2), Some("notes-2.txt"));
    assert_eq!(file_of(9), Some("notes-9.txt"));
    assert_eq!(file_of(0), None);
    assert_eq!(file_of(10), None);
}
