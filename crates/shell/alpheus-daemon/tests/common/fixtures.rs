//! Where a recorded fixture is. A recording belongs to the crate whose reader it feeds
//! (`alpheus-compositor`, `alpheus-sources`, `alpheus-sources-dbus`); the daemon's own are the ones
//! only its harness reads. The daemon's tests read every one of them through here: no file is
//! linked or copied from one crate's `tests/fixtures` into another's.

use std::path::{Path, PathBuf};

/// The crates whose `tests/fixtures` the daemon's tests read, the daemon's own first.
const OWNERS: [&str; 4] = ["alpheus-daemon", "alpheus-compositor", "alpheus-sources", "alpheus-sources-dbus"];

/// The `tests/fixtures` folder of a crate of the workspace.
pub fn of(krate: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(krate).join("tests/fixtures")
}

/// The fixture of that file name, in the crate that owns it. A name no owner holds panics.
pub fn path(name: &str) -> PathBuf {
    OWNERS.iter().map(|krate| of(krate).join(name)).find(|p| p.is_file()).unwrap_or_else(|| panic!("no fixture named {name}"))
}
