//! `Answer`, what the person answered on the card.

/// The card's answer; the typed bytes stay in the shell's field and come with `step`'s `secret`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Password,
    Confirmed,
    Cancelled,
}
