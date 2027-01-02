//! A countdown's name, given from the launcher. It is the user's own words: never logged, and
//! never written to the state file.

use crate::focus::change::Change;
use crate::focus::end::End;
use crate::focus::timer::Timer as Model;
use alpheus_vocab::notify::incoming::Incoming;

/// The name once `change` has made the timer `after`: kept by the countdown it names, gone with it
/// (a new countdown starts unnamed).
pub fn label_after(label: Option<String>, change: Change, after: &Model) -> Option<String> {
    let same = matches!(after, Model::Countdown { .. }) && !matches!(change, Change::Countdown(_));
    label.filter(|_| same)
}

/// `n` with the countdown's name in front of its body.
pub fn named(mut n: Incoming, end: End, label: Option<&str>) -> Incoming {
    if let (End::Countdown { .. }, Some(label)) = (end, label) {
        n.body = format!("{label} \u{b7} {}", n.body);
    }
    n
}
