use super::*;

#[test]
fn a_surface_that_cannot_open_falls_back_to_the_terminal_only_with_one() {
    assert_eq!(on_failure(true), Fallback::Terminal);
    assert_eq!(on_failure(false), Fallback::Message);
}

#[test]
fn a_terminal_needs_a_tty_on_both_streams_and_a_controlling_terminal() {
    // A compositor started from a VT hands its tty to the bindings' children: both streams are
    // TTYs, but the children (setsid) have no controlling terminal. A surface, not a terminal.
    assert!(!is_terminal(true, false));
    assert!(!is_terminal(false, true));
    assert!(!is_terminal(false, false));
    assert!(is_terminal(true, true));
}
