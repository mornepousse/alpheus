//! Test helpers this crate's tests share with the tests of the launcher's glue (the `testing` feature).

use alpheus_launcher_kit::files::file_kind::FileKind;
use alpheus_launcher_kit::files::recent_file::RecentFile;

/// A recent file or folder at `path`, with nothing else known of it.
pub fn file(path: &str, folder: bool) -> RecentFile {
    RecentFile {
        path: path.into(),
        href: format!("file://{path}"),
        recency: 0,
        kind: if folder { FileKind::Folder } else { FileKind::File },
        mime: None,
        remote: false,
        missing: false,
        facts: None,
    }
}
