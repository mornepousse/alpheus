//! Tests of the saved values: a key removed takes its emptied tables with it.

use crate::settings::tests::support::{k, saved};

#[test]
fn removing_a_key_prunes_its_tables() {
    let mut s = saved(&[("launcher.wallpaper.dir", r#""/walls""#), ("launcher.rows", "9"), ("auto.shield.trusted_wifi", r#"["home-5g"]"#)]);
    assert!(s.remove(k("launcher.wallpaper.dir")));
    assert!(!s.remove(k("launcher.wallpaper.dir")));
    assert_eq!(s.launcher.len(), 1, "the wallpaper table went with its last key");
    assert!(s.remove(k("auto.shield.trusted_wifi")) && s.bar.is_empty());
    assert_eq!(s.len(), 1);
}
