//! `Canvas`, the band one frame's passes paint, with what every pass reads to paint it.
//!
//! The painter builds one per frame, on the stack, and lends it to each pass in turn.

use super::background::Background;
use alpheus_common::theme::roles::Roles;

pub(crate) struct Canvas<'a> {
    px: &'a mut [u8],
    size: (u32, u32),
    metrics: (i32, f32),
    theme: (&'a Roles, &'a Background<'a>),
}

impl<'a> Canvas<'a> {
    /// `px` is `size` = (width, band) pixels or more (a floating band's shadow rows follow it);
    /// `metrics` = (scale, advance of a cell); `theme` = (roles, background).
    pub(crate) fn new(px: &'a mut [u8], size: (u32, u32), metrics: (i32, f32), theme: (&'a Roles, &'a Background<'a>)) -> Self {
        Canvas { px, size, metrics, theme }
    }

    pub(crate) fn px(&mut self) -> &mut [u8] {
        self.px
    }

    /// (width, band) in physical px.
    pub(crate) fn size(&self) -> (u32, u32) {
        self.size
    }

    /// (scale, advance of a cell).
    pub(crate) fn metrics(&self) -> (i32, f32) {
        self.metrics
    }

    /// (roles, background).
    pub(crate) fn theme(&self) -> (&'a Roles, &'a Background<'a>) {
        self.theme
    }
}
