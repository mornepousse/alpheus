//! The configuration wiki's `config.toml` examples (`docs/wiki/examples/`) load with the control
//! center's loader. The pages, the links and the other files' examples are the daemon's
//! (`alpheus-daemon/tests/wiki.rs`).

use alpheus_center::config::Config;
use std::path::Path;

/// What `Config::load` does not check in a control-center example: the key bindings are checked
/// later by the control center's keymap, which this test does not build.
fn unchecked_config(text: &str) -> Option<String> {
    let keys = text.lines().any(|l| {
        let l = l.trim_start();
        l.starts_with("[keys]") || l.starts_with("[keys.")
    });
    keys.then(|| "holds [keys]: the keymap is not checked by this test, keep it out of the examples".to_string())
}

#[test]
fn every_config_example_loads_without_a_warning() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/wiki/examples");
    let mut loaded = 0;
    for entry in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.ends_with(".config.toml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        if let Some(why) = unchecked_config(&text) {
            panic!("{name}: {why}");
        }
        let w = Config::load(&path).1;
        assert!(w.is_none(), "{name}: {w:?}");
        loaded += 1;
    }
    assert!(loaded > 0, "docs/wiki/examples/ holds no config.toml example");
}

#[test]
fn a_config_example_with_key_bindings_is_refused() {
    let err = unchecked_config("[keys.bindings]\nquit = \"q\"\n").unwrap();
    assert!(err.contains("keymap"), "{err}");
    assert!(unchecked_config("[ui]\n").is_none());
}
