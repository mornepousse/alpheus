//! What Open folder runs and the file's URI: the pure half of `show`, no loop and no `App`.

use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::scope::Spawner;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_launcher_kit::files::recent_file::RecentFile;
use std::fmt::Write;

/// What Open folder runs: the `gdbus` call, and the `open` of the parent for when it fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowItems {
    pub gdbus: Vec<String>,
    /// Unwrapped, with the scope it starts in.
    pub fallback: Option<(Spawner, Argv)>,
}

/// `file://` plus the path, every byte percent-encoded except `A-Z a-z 0-9 - . _ ~ /`: the result
/// holds no quote, space or `%` that is not an escape, so it sits inside a D-Bus string literal
/// as one element.
pub fn path_uri(path: &str) -> String {
    let mut uri = String::with_capacity(7 + path.len());
    uri.push_str("file://");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
            uri.push(char::from(b));
        } else {
            let _ = write!(uri, "%{b:02X}");
        }
    }
    uri
}

/// The call that shows `file` selected in its folder (a folder row shows itself, in its parent) and
/// the fallback: `open` then the parent, to start in `spawner`'s scope as every launch is; none without an `open`.
pub fn show_items(file: &RecentFile, config: &LauncherConfig, spawner: Spawner) -> ShowItems {
    let gdbus = [
        "gdbus",
        "call",
        "--session",
        "--dest",
        "org.freedesktop.FileManager1",
        "--object-path",
        "/org/freedesktop/FileManager1",
        "--method",
        "org.freedesktop.FileManager1.ShowItems",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .chain([format!("['{}']", path_uri(&file.path)), String::new(), "--timeout".into(), "2".into()])
    .collect();
    let fallback = config.open.as_ref().and_then(|open| Some((spawner, open.with_arg(file.parent()).ok()?)));
    ShowItems { gdbus, fallback }
}
