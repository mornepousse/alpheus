//! `Chosen`, what the popup's selection points at, kept across changes.

/// The selected row by what it shows, not by its number: rows and players come and go, so a number
/// would soon point at another row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen {
    Time,
    Buttons,
    /// A player, by bus name.
    Player(String),
}
