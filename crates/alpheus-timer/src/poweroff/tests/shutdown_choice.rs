//! Tests of the shutdown's choices (`shutdown_choice.rs`): the labels and what each asks for.

use crate::focus::timer::MINUTE_MS;
use crate::poweroff::shutdown_choice::{ShutdownChoice, choice_of};
use alpheus_bar::launch::shutdown::shutdown_labels as labels;

#[test]
fn the_choices_are_the_five_durations_and_a_cancel_while_one_is_pending() {
    let idle = labels(None);
    assert_eq!(idle, ["30 min", "1 h", "1 h 30", "2 h", "3 h"]);
    let pending = labels(Some(80 * MINUTE_MS));
    assert_eq!(pending[0], "Cancel shutdown (in 1h20)");
    assert_eq!(&pending[1..], ["30 min", "1 h", "1 h 30", "2 h", "3 h"]);
    assert_eq!(choice_of("30 min"), Some(ShutdownChoice::After(30 * MINUTE_MS)));
    assert_eq!(choice_of("1 h"), Some(ShutdownChoice::After(60 * MINUTE_MS)));
    assert_eq!(choice_of("1 h 30"), Some(ShutdownChoice::After(90 * MINUTE_MS)));
    assert_eq!(choice_of("2 h"), Some(ShutdownChoice::After(120 * MINUTE_MS)));
    assert_eq!(choice_of("3 h"), Some(ShutdownChoice::After(180 * MINUTE_MS)));
    assert_eq!(choice_of(&pending[0]), Some(ShutdownChoice::Cancel));
    assert_eq!(choice_of("Cancel shutdown"), Some(ShutdownChoice::Cancel));
    assert_eq!(choice_of("4 h"), None);
}
