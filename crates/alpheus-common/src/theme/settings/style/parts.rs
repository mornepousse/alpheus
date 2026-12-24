//! `StyleParts`, the three parts a style is made of.

use super::decoration::Decoration;
use super::shape::Shape;
use super::surface::Surface;

/// The three parts a style is made of; consumers match on one part, never on the names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StyleParts {
    pub shape: Shape,
    pub surface: Surface,
    pub decoration: Decoration,
}
