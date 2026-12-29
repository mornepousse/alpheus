use crate::process::terminal::*;

#[test]
fn a_terminal_needs_a_tty_on_both_streams_and_a_controlling_terminal() {
    // A compositor started from a VT hands its tty to the bindings' children: both streams are
    // TTYs, but the children (setsid) have no controlling terminal. Not a terminal.
    assert!(!is_terminal(true, false));
    assert!(!is_terminal(false, true));
    assert!(!is_terminal(false, false));
    assert!(is_terminal(true, true));
}
