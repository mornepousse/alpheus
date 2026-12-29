//! `Decoration`, the decoration part of a style.

/// What is drawn on or between the blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decoration {
    Separators,
    Underline,
    Arrows,
    RoundCaps,
    Blocks,
    None,
    Capsules,
    Rails,
    Wells,
    Chips,
    Dots,
    Brackets,
    Dividers,
}
