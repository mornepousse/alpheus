//! What a box's outermost content is: the frame's margins are measured to it.

/// What a box's outermost content is (`Fonts::boxed_frame`): letters, whose ink the frame's
/// visible margin is measured to, or shapes (the Super+X panel's chips, bands and card), whose
/// edges it is measured to instead, so the margin stays the same on every side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edge {
    #[default]
    Text,
    Shapes,
}
