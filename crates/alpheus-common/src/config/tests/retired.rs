//! Tests of the retired keys' warning.

use crate::config::retired::*;

#[test]
fn each_warning_names_key_replacement_and_version() {
    let sample = RetiredKey { file: "bar.toml", key: "[tray] tooltips", replacement: "tooltips", refused_from: "99.0.0" };
    assert_eq!(warning(&sample), "bar.toml: [tray] tooltips is retired, use tooltips; it is refused from 99.0.0");
    for k in RETIRED_KEYS {
        let w = warning(k);
        assert!(w.contains(k.key) && w.contains(k.replacement) && w.contains(k.refused_from));
    }
}
