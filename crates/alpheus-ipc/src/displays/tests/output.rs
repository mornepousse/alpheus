//! Tests of `Output`: what names it, the short names, the count of enabled outputs.

use crate::displays::output::*;
use crate::displays::testing::*;

#[test]
fn short_names_test() {
    assert_eq!(short_names(&machine()), vec!["Laptop", "Alpha", "Bravo"]);
    let two =
        vec![on("DVI-I-1", "Bravo Modèle 2 SERIE0002", 1920, 1080, 0, 0), on("DVI-I-2", "Bravo Modèle 2 SERIE0003", 1920, 1080, 1920, 0)];
    assert_eq!(short_names(&two), vec!["Bravo DVI-I-1", "Bravo DVI-I-2"], "same brand: connector appended");
    assert_eq!(short_names(&[on("HDMI-A-2", "  ", 1920, 1080, 0, 0)]), vec!["HDMI-A-2"], "without a description");
    assert_eq!(short_from_description(BRAVO), "Bravo");
}

#[test]
fn is_matches_identity_or_compositor_description() {
    let mut o = on("DP-1", "Acme Panel S1", 1920, 1080, 0, 0);
    assert!(o.is("Acme Panel S1") && !o.is("Acme Panel"));
    assert!(!o.is(""), "an empty compositor description matches nothing");
    o.compositor_description = "Acme Panel".into();
    assert!(o.is("Acme Panel S1") && o.is("Acme Panel") && !o.is("Other"));
}

#[test]
fn active_screen_count() {
    let mut v = machine();
    assert_eq!(active_count(&v), 3);
    v[0].active = None;
    assert_eq!(active_count(&v), 2);
}
