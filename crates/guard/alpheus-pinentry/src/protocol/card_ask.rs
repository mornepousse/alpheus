//! `CardAsk`, the card a line asks for.

/// The card a line asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAsk {
    Pin,
    Confirm { one_button: bool },
}
