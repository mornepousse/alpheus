//! The tests of `desktop/desktop_entry.rs`.

use crate::desktop::desktop_entry::desktop_id;
use std::path::Path;

#[test]
fn desktop_ids_join_subdirectories_with_dashes() {
    let apps = Path::new("/share/applications");
    let id = |f: &str| desktop_id(apps, Path::new(f));
    assert_eq!(id("/share/applications/foo.desktop").as_deref(), Some("foo.desktop"));
    assert_eq!(id("/share/applications/kde/foo.desktop").as_deref(), Some("kde-foo.desktop"));
    assert_eq!(id("/share/applications/a/b/c.desktop").as_deref(), Some("a-b-c.desktop"));
    assert_eq!(id("/other/foo.desktop"), None);
    assert_eq!(id("/share/applications/foo.txt"), None);
    assert_eq!(id("/share/applications/.desktop"), None);
}
