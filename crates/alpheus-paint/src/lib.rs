//! The painting core shared by the bar daemon and the control center's surface.
//!
//! Fonts loaded once and their glyphs rasterised through cosmic-text, the pixel primitives over a
//! premultiplied ARGB8888 buffer, the rounded-corner masks and the frame of a boxed surface. What
//! it paints is decided by its callers (the daemon's grid painting, the surface's cell painting):
//! this crate knows neither a grid nor a widget.
//!
//! Never:
//! - depend on Wayland, ratatui or D-Bus (`the_paint_crate_carries_neither_ratatui_nor_dbus`);
//! - grow without bound: the glyph cache, the shape memo and the font database are capped;
//! - paint with anything but the theme's roles, which callers pass in.
//!
//! See: docs/ARCHITECTURE.md ("The core"), docs/measurements.md.

pub mod fonts;
pub mod frame;
pub mod masks;
pub mod memory;
pub mod overlay;
pub mod pixels;
