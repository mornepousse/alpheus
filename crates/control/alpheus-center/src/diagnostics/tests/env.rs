//! Tests of the session variables' reading.

use crate::diagnostics::env::*;

#[test]
fn show_environment_keeps_two_names_only() {
    let text = include_str!("../../../tests/fixtures/diag-show-environment.txt");
    let vars = session_vars(text, &["WAYLAND_DISPLAY", "XDG_CURRENT_DESKTOP", "MISSING"]);
    assert_eq!(
        vars,
        [("WAYLAND_DISPLAY".to_string(), "wayland-1".to_string()), ("XDG_CURRENT_DESKTOP".to_string(), "example".to_string())]
    );
    assert!(!format!("{vars:?}").contains("SECRET_TOKEN"));
    assert!(!format!("{vars:?}").contains("abc"));
}

#[test]
fn quoted_values_and_hostile_text() {
    let vars = session_vars("A=$'x y'\nB=ok\u{1b}[2J\n=empty name\nA2=nope\n", &["A", "B"]);
    assert_eq!(vars, [("A".to_string(), "x y".to_string()), ("B".to_string(), "ok".to_string())]);
}
