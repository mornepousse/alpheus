//! `Canvas`, the band one frame's passes paint, with what every pass reads to paint it.
//!
//! The painter builds one per frame, on the stack, and lends it to each pass in turn.

use super::background::Background;
use alpheus_common::theme::roles::Roles;

pub(crate) struct Canvas<'a> {
    px: &'a mut [u8],
    width: u32,
    band: u32,
    scale: i32,
    advance: f32,
    roles: &'a Roles,
    bg: &'a Background<'a>,
}

impl<'a> Canvas<'a> {
    /// `px` is `size` = (width, band) pixels or more (a floating band's shadow rows follow it);
    /// `metrics` = (scale, advance of a cell); `theme` = (roles, background).
    pub(crate) fn new(px: &'a mut [u8], size: (u32, u32), metrics: (i32, f32), theme: (&'a Roles, &'a Background<'a>)) -> Self {
        let ((width, band), (scale, advance), (roles, bg)) = (size, metrics, theme);
        Canvas { px, width, band, scale, advance, roles, bg }
    }

    pub(crate) fn px(&mut self) -> &mut [u8] {
        self.px
    }

    /// In physical px.
    pub(crate) fn width(&self) -> u32 {
        self.width
    }

    /// The band's height in physical px.
    pub(crate) fn band(&self) -> u32 {
        self.band
    }

    pub(crate) fn scale(&self) -> i32 {
        self.scale
    }

    /// Advance of a cell.
    pub(crate) fn advance(&self) -> f32 {
        self.advance
    }

    pub(crate) fn roles(&self) -> &'a Roles {
        self.roles
    }

    pub(crate) fn bg(&self) -> &'a Background<'a> {
        self.bg
    }
}
