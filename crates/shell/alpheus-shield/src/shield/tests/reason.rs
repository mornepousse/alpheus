//! Tests of the reasons' fixed words.

use crate::shield::state::reason::Reason;

#[test]
fn each_reason_has_its_fixed_words() {
    let all = [
        (Reason::Exit(126), "exit 126"),
        (Reason::Killed, "killed"),
        (Reason::OutputTooLong, "output too long"),
        (Reason::NoChangeAfter, "no change after the command"),
        (Reason::NoChangeIn60, "no change in 60 s"),
        (Reason::TimedOut, "timed out"),
        (Reason::NotFound, "program not found"),
        (Reason::CouldNotStart, "could not start"),
    ];
    for (r, t) in all {
        assert_eq!(r.text(), t);
    }
}
