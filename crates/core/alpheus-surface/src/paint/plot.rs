//! A graph's series in pixels: whole-pixel columns that tile the width exactly at any scale.

use super::color::color;
use crate::boxed::graph::Graph;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::pixels::{mix, rect};

/// Share of a graph's ink (percent) in the body under its line.
pub const BODY_ALPHA: u16 = 40;

/// Draws `g`'s series in the physical-pixel rectangle `area` = (x0, y0, x1, y1) of `px`
/// (`width` x `height`), clipped to the buffer. The baseline takes the bottom `stroke` rows of the
/// area and the bodies stand on it. Point `i` of `n` covers `[W*i/n, W*(i+1)/n)` columns, so the
/// blocks tile the width exactly; only exact colours are written (crisp at any scale).
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub fn plot(
    px: &mut [u8],
    width: u32,
    height: u32,
    area: (u32, u32, u32, u32),
    g: &Graph,
    roles: &Roles,
    base: Rgb,
    stroke: u32,
    scale: i32,
) {
    let (x0, y0, x1, y1) = area;
    if x1 <= x0 || y1 <= y0 || px.len() < width as usize * height as usize * 4 {
        return;
    }
    let bottom = y1.saturating_sub(stroke).max(y0);
    rect(px, width, height, (x0, x1), (bottom, y1), roles.border_over(base));
    let (w, full, tick) = (u64::from(x1 - x0), u64::from(bottom - y0), scale.max(1) as u32);
    // The filled series first, then the lines, over them.
    for fill in [true, false] {
        for s in g.series.iter().filter(|s| s.fill == fill) {
            let n = s.points.len() as u64;
            let ink = color(roles, base, s.ink);
            for (i, v) in s.points.iter().enumerate() {
                let Some(v) = v.filter(|v| *v > 0) else { continue };
                let (i, v) = (i as u64, u64::from(v.min(1000)));
                let (a, b) = (x0 + (w * i / n) as u32, x0 + (w * (i + 1) / n) as u32);
                let h = ((v * full / 1000) as u32).max(tick).min(bottom - y0);
                let top = bottom - h;
                if fill {
                    rect(px, width, height, (a, b), (top, bottom), mix(ink, base, BODY_ALPHA));
                }
                rect(px, width, height, (a, b), (top, (top + tick).min(bottom)), ink);
            }
        }
    }
}
