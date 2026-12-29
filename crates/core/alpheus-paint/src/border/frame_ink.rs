//! `FrameInk`, the colour a boxed surface's frame is drawn in.

/// The colour of a boxed surface's frame: the border (popups, the launcher, a bubble), or `urgent`
/// for a critical notification's bubble. Separators and the divider always
/// keep the border.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameInk {
    Border,
    Urgent,
}
