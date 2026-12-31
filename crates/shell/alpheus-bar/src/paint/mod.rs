//! The bar's painting: the painter, its per-style passes, the look, the geometry.
//!
//! The look is what the painter reads of a style; the geometry is the background's.

pub mod background;
pub mod bar_frame;
pub mod bar_geometry;
mod canvas;
mod decorations;
#[cfg(test)]
pub(crate) mod doc_renders;
mod look;
pub mod painter;
pub mod rect;
mod spans;
pub(crate) mod styles;
mod surfaces;
#[cfg(any(test, feature = "testing"))]
#[allow(clippy::expect_used, reason = "test helpers: a broken fixture must fail its test")]
pub mod testing;

#[cfg(test)]
use crate::layout::grid::{Grid, group::Group, tint::Tint};
#[cfg(test)]
use crate::layout::grid::{cell::CONT, hue::Hue};
#[cfg(test)]
use crate::layout::placement::{band_inset, band_top};
#[cfg(test)]
use crate::widgets::boxed::{Boxed, Edge, Graph, Shape, ShapeKind};
#[cfg(test)]
use alpheus_common::theme::rgb::Rgb;
#[cfg(test)]
use alpheus_common::theme::roles::Roles;
#[cfg(test)]
use alpheus_common::theme::settings::style::BarStyle;
#[cfg(test)]
use alpheus_common::theme::settings::style::shape::Shape as StyleShape;
#[cfg(test)]
use alpheus_config::bar::bar_config::FontConfig;
#[cfg(test)]
use alpheus_paint::border::frame::CHIP_INSET;
#[cfg(test)]
use alpheus_paint::border::frame::Frame;
#[cfg(test)]
use alpheus_paint::border::frame_ink::FrameInk;
#[cfg(test)]
use alpheus_paint::border::ink::Ink;
#[cfg(test)]
use alpheus_paint::fonts::Fonts;
#[cfg(test)]
use alpheus_paint::fonts::MAX_CACHE;
#[cfg(test)]
use alpheus_paint::glyphs::blend::blend;
#[cfg(test)]
use alpheus_paint::glyphs::inventory::{find_replacement, no_upright_face};
#[cfg(test)]
use alpheus_paint::glyphs::shaped_glyph::attrs;
#[cfg(test)]
use alpheus_paint::overlay::cells::columns;
#[cfg(test)]
use alpheus_paint::pixels::fill;
#[cfg(test)]
use alpheus_paint::pixels::{mix, pixel, rect};
#[cfg(test)]
use alpheus_surface::paint::color::color;
#[cfg(test)]
use alpheus_surface::paint::shapes::{CARD_RADIUS, OFF_TRACK_ALPHA};
#[cfg(test)]
use alpheus_surface::paint::{
    grid_paint::GridPaint,
    plot::{BODY_ALPHA, plot},
};
#[cfg(test)]
use cosmic_text::{Color, Shaping, Weight, fontdb};
#[cfg(test)]
use painter::{BarPaint, band_rows, column_under};
#[cfg(test)]
use std::path::{Path, PathBuf};
#[cfg(test)]
use styles::{blocks, floating, halo};

#[cfg(test)]
mod tests;
