//! Painting the shapes of a `Boxed` and where its rows start: `row_y`, the one function the
//! painter and the hit test share to place a row, a shape edge or a separator.

use super::*;

/// The physical row of `slot`'s top in a box whose first slot starts at `top`, drawn `nudge`
/// eighths of a row (`EIGHTHS`) lower (negative: higher). The painter and the hit test share it:
/// a click lands on the row drawn under it.
pub(crate) fn row_y(top: u32, slot: usize, nudge: i16, row_height: u32) -> u32 {
    let shift = (i64::from(nudge) * i64::from(row_height)).div_euclid(i64::from(EIGHTHS));
    let y =
        i64::from(top).saturating_add(i64::try_from(slot).unwrap_or(i64::MAX).saturating_mul(i64::from(row_height))).saturating_add(shift);
    u32::try_from(y.max(0)).unwrap_or(u32::MAX)
}

/// `b`'s shapes, in order, cut to the cells' area (a shape past the last row or column never
/// reaches the frame's margin): each filled (`shape_fill`), then its corners rounded with the
/// bar's masks onto what was under it.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_shapes(
    fonts: &mut Fonts,
    b: &Boxed,
    roles: &Roles,
    px: &mut [u8],
    width: u32,
    height: u32,
    row_height: u32,
    frame: &Frame,
    scale: i32,
) {
    let e = scale.max(1) as u32;
    let clip = ((frame.side, width.saturating_sub(frame.side)), (frame.top, height.saturating_sub(frame.bottom)));
    for sh in &b.shapes {
        let (col, cols) = (usize::from(sh.col), usize::from(shape_columns(sh)));
        let x = (frame.side.saturating_add(fonts.edge(col)), frame.side.saturating_add(fonts.edge(col + cols)));
        let y = (
            row_y(frame.top, sh.row, sh.nudge.0, row_height),
            row_y(frame.top, sh.row.saturating_add(usize::from(sh.rows)), sh.nudge.1, row_height),
        );
        let inset = CHIP_INSET * e;
        let fill = shape_fill(roles, roles.popup_bg, sh.kind);
        // A tile's ring and an off track take `fg_dim` over whatever they lie on (the list,
        // the selected row's band, a card), read from the pixels already painted, so each
        // stands out of all of them.
        let under = |px: &[u8], x: u32, y: u32| pixel(px, width, x, y).unwrap_or(roles.popup_bg);
        match sh.kind {
            ShapeKind::Card => fonts.rounded(px, width, height, x, y, clip, fill, CARD_RADIUS, scale),
            ShapeKind::Band => fonts.rounded(px, width, height, x, y, clip, fill, BAND_RADIUS, scale),
            ShapeKind::Chip(_) => {
                let y = (y.0.saturating_add(inset), y.1.saturating_sub(inset));
                fonts.rounded(px, width, height, x, y, clip, fill, CHIP_RADIUS, scale);
            }
            ShapeKind::Key(_) => {
                let y = (y.0.saturating_add(inset + KEY_EXTRA_INSET.0 * e), y.1.saturating_sub(inset + KEY_EXTRA_INSET.1 * e));
                fonts.rounded(px, width, height, x, y, clip, fill, CHIP_RADIUS, scale);
            }
            ShapeKind::Tile | ShapeKind::Ringed(_) => {
                // A ring one logical px wide, then the fill inside it, rounded onto the ring.
                let y = (y.0.saturating_add(inset), y.1.saturating_sub(inset));
                let ring = mix(roles.fg_dim, under(px, x.0, y.0.midpoint(y.1)), TILE_RING_ALPHA);
                fonts.rounded(px, width, height, x, y, clip, ring, CHIP_RADIUS, scale);
                let inner = ((x.0.saturating_add(e), x.1.saturating_sub(e)), (y.0.saturating_add(e), y.1.saturating_sub(e)));
                fonts.rounded(px, width, height, inner.0, inner.1, clip, fill, CHIP_RADIUS - 1, scale);
            }
            ShapeKind::Switch(on) | ShapeKind::PanelSwitch(on) => {
                let panel = matches!(sh.kind, ShapeKind::PanelSwitch(_));
                // A capsule five eighths as tall as it is wide (at most its rows less the
                // insets), centred on its rows; the knob a disc one logical px inside it.
                let w = x.1.saturating_sub(x.0);
                let h = y.1.saturating_sub(y.0).saturating_sub(2 * inset).min(w.saturating_mul(5) / 8);
                let top = y.0.saturating_add((y.1.saturating_sub(y.0) - h) / 2);
                // Off, `fg_dim` over whatever the track lies on (the list, the selected row's
                // band, a card), so it stands out of each. The panel's is `fg` and its off knob
                // the dark surface colour.
                let fill = match (on, panel) {
                    (true, _) => fill,
                    (false, false) => mix(roles.fg_dim, under(px, x.0, top), OFF_TRACK_ALPHA),
                    (false, true) => mix(roles.fg, under(px, x.0, top), PANEL_OFF_TRACK_ALPHA),
                };
                fonts.rounded(px, width, height, x, (top, top.saturating_add(h)), clip, fill, h / (2 * e), scale);
                let d = h.saturating_sub(2 * e);
                let left = if on { x.1.saturating_sub(e + d) } else { x.0.saturating_add(e) };
                let knob = (left, left.saturating_add(d));
                let y = (top.saturating_add(e), top.saturating_add(e + d));
                fonts.rounded(px, width, height, knob, y, clip, if on || !panel { roles.fg } else { roles.popup_bg }, d / (2 * e), scale);
            }
        }
        if let Some((ch, fallback, tint)) = sh.glyph {
            let ink = color(roles, fill, tint);
            // A character no loaded face draws inks nothing: its fallback takes its place.
            if !fonts.centred_glyph(ch, x, y, ink, px, width, height) {
                fonts.centred_glyph(fallback, x, y, ink, px, width, height);
            }
        }
    }
}
