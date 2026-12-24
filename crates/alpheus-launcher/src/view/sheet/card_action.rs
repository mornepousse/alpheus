//! `CardAction`, one action line of the card.

use std::borrow::Cow;

/// A line of the card's actions: its words, and the keys at its right (up to three).
#[derive(Debug, Clone)]
pub struct CardAction<'a> {
    pub label: Cow<'a, str>,
    pub keys: [Option<Cow<'a, str>>; 3],
}
