//! A `bar.toml` written to a temporary folder, for the tests that load a file.

use alpheus_common::temp_path::TempPath;

pub(super) fn file(name: &str, content: &str) -> TempPath {
    let p = TempPath::dir(&format!("bar-{name}")).below("bar.toml");
    std::fs::write(&p, content).unwrap();
    p
}
