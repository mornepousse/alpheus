//! Pixel tests of the band surfaces: `ghost`, `gradient`, `stripe`, `fade` and `raised`
//! (`surfaces.rs`), at scales 1 and 2. The helpers are `bar_shapes`'.

use super::super::*;
use super::bar_shapes::{COLUMNS, Painted, background, fonts, opaque, two_blocks};
use crate::layout::grid::Grid;
use crate::layout::placement::Placement;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_config::bar::bar_config::DEFAULT_HEIGHT;

/// `style`'s empty bar painted at `scale` on the surface its placement gives it.
fn bar(p: &mut Fonts, style: BarStyle, opacity: f32, roles: &Roles, scale: i32) -> Painted {
    let groups = two_blocks(None);
    let bg = background(style, opacity, ModuleColors::Icons, &groups);
    let rows = Placement::for_style(style, DEFAULT_HEIGHT).surface_height;
    Painted::new(p, &Grid::empty(COLUMNS), roles, &bg, scale, rows)
}

/// The band's rows and the corner radius, physical px.
fn band_and_radius(s: &Painted) -> (u32, u32) {
    (DEFAULT_HEIGHT * s.e, 10 * s.e)
}

fn dist(a: [u8; 4], Rgb(r, g, b): Rgb) -> u32 {
    [(a[0], r), (a[1], g), (a[2], b)].into_iter().map(|(x, y)| u32::from(x).abs_diff(u32::from(y))).sum()
}

/// The veil is `bar_bg` at half of `opacity`, premultiplied.
#[test]
fn ghost_veil_follows_opacity() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        for (opacity, alpha) in [(0.3, 38u8), (0.8, 102), (1.0, 128)] {
            let s = bar(&mut p, BarStyle::Ghost, opacity, &roles, scale);
            let (band, _) = band_and_radius(&s);
            let px = s.at(s.w / 2, band / 2);
            assert_eq!(px, premultiplied_rgba(roles.bar_bg, alpha), "scale {scale}, opacity {opacity}");
        }
    }
}

/// The veil's alpha is half the opacity, rounded; a value that is not a number counts as opaque,
/// and an excess is clamped: never a transparent bar from a bad value.
#[test]
fn the_veil_alpha_is_half_the_opacity_clamped() {
    assert_eq!(surfaces::veil_alpha(0.8), 102);
    assert_eq!(surfaces::veil_alpha(1.0), 128, "round(127.5)");
    assert_eq!(surfaces::veil_alpha(0.0), 0);
    assert_eq!(surfaces::veil_alpha(7.0), 128, "clamped");
    assert_eq!(surfaces::veil_alpha(f32::NAN), 128, "as opacity 1.0");
}

/// `bar_bg` at `alpha`, as `Painted::at` reads it: (r, g, b, a) premultiplied.
fn premultiplied_rgba(Rgb(r, g, b): Rgb, alpha: u8) -> [u8; 4] {
    let m = |c: u8| ((u16::from(c) * u16::from(alpha) + 127) / 255) as u8;
    [m(r), m(g), m(b), alpha]
}

/// The outline is one logical px of `accent`, opaque, along the four sides between the corners,
/// and rings the corners; inside it the veil.
#[test]
fn ghost_outline_is_accent_and_whole() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Ghost, 0.8, &roles, scale);
        let (band, r) = band_and_radius(&s);
        let (x, veil) = (s.w / 2, premultiplied_rgba(roles.bar_bg, 102));
        for k in 0..s.e {
            assert_eq!(s.at(x, k), opaque(roles.accent), "scale {scale}: top row {k}");
            assert_eq!(s.at(x, band - 1 - k), opaque(roles.accent), "scale {scale}: bottom row {k}");
            assert_eq!(s.at(k, band / 2), opaque(roles.accent), "scale {scale}: left column {k}");
            assert_eq!(s.at(s.w - 1 - k, band / 2), opaque(roles.accent), "scale {scale}: right column {k}");
        }
        assert_eq!(s.at(x, s.e), veil, "scale {scale}: one px only");
        assert_eq!(s.at(r, 0), opaque(roles.accent), "scale {scale}: the straight stroke starts where the arc ends");
        assert!(
            (0..r).any(|i| (1..255).contains(&s.at(i, i)[3]) || s.at(i, i)[..3] == opaque(roles.accent)[..3]),
            "scale {scale}: the arc is inked"
        );
        assert_eq!(s.at(0, 0), [0, 0, 0, 0], "scale {scale}: the very corner stays transparent");
    }
}

#[test]
fn ghost_has_no_shadow() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Ghost, 0.8, &roles, scale);
        let (band, _) = band_and_radius(&s);
        assert!(s.h > band, "scale {scale}: floating's surface keeps rows under the band");
        for y in band..s.h {
            for x in 0..s.w {
                assert_eq!(s.at(x, y), [0, 0, 0, 0], "scale {scale}: ({x}, {y})");
            }
        }
    }
}

/// The outline's colour on the top row runs purple, blue, cyan: each sample is nearest its hue.
#[test]
fn gradient_outline_runs_purple_blue_cyan() {
    let roles = Roles::default();
    let mut p = fonts();
    let hues = [roles.hues.purple, roles.hues.blue, roles.hues.cyan];
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Gradient, 0.8, &roles, scale);
        let (band, r) = band_and_radius(&s);
        for (x, want) in [(r, 0), (s.w / 2, 1), (s.w - r - 1, 2)] {
            let at = s.at(x, 0);
            let nearest = (0..3).min_by_key(|&i| dist(at, hues[i])).unwrap();
            assert_eq!((nearest, at[3]), (want, 255), "scale {scale}, x {x}: {at:?}");
        }
        assert_eq!(s.at(0, band / 2), opaque(roles.hues.purple), "scale {scale}: the left end is purple");
        assert_eq!(s.at(s.w - 1, band / 2), opaque(roles.hues.cyan), "scale {scale}: the right end is cyan");
        let x = s.w / 2;
        assert_eq!(s.at(x, 0), s.at(x, 2 * s.e - 1), "scale {scale}: two logical px thick");
        assert_eq!(s.at(x, 2 * s.e), opaque(roles.bar_bg), "scale {scale}: and no more");
        assert_eq!(s.at(x, band - 1), s.at(x, 0), "scale {scale}: the bottom side too");
    }
}

/// The line is two logical px of `accent` on the band's bottom between the corner arcs, not in them.
#[test]
fn stripe_stays_between_the_corners() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Stripe, 0.8, &roles, scale);
        let (band, r) = band_and_radius(&s);
        for y in band - 2 * s.e..band {
            for x in [r, s.w / 2, s.w - r - 1] {
                assert_eq!(s.at(x, y), opaque(roles.accent), "scale {scale}: ({x}, {y})");
            }
        }
        assert_ne!(s.at(r - 1, band - 1), opaque(roles.accent), "scale {scale}: not into the arc");
        assert_ne!(s.at(s.w - r, band - 1), opaque(roles.accent), "scale {scale}: nor the right one");
        assert_eq!(s.at(s.w / 2, band - 2 * s.e - 1), opaque(roles.bar_bg), "scale {scale}: two px, no more");
        assert_eq!(s.at(s.w / 2, 0), opaque(roles.bar_bg), "scale {scale}: nothing on top");
    }
}

/// Only the ends are tinted: the centre is `bar_bg`, the left end leans purple, the right blue.
#[test]
fn fade_tints_only_the_ends() {
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Fade, 0.8, &roles, scale);
        let (band, r) = band_and_radius(&s);
        let y = band / 2;
        assert_eq!(s.at(s.w / 2, y), opaque(roles.bar_bg), "scale {scale}: the centre");
        let reach = s.w * 40 / 100;
        for x in [reach, s.w - 1 - reach] {
            assert_eq!(s.at(x, y), opaque(roles.bar_bg), "scale {scale}: past 35 % ({x})");
        }
        let (left, right) = (s.at(r, y), s.at(s.w - 1 - r, y));
        assert_ne!(left, opaque(roles.bar_bg), "scale {scale}: left tinted");
        assert_ne!(right, opaque(roles.bar_bg), "scale {scale}: right tinted");
        // The tint is 0.2 at the very end, falling linearly to 0 at 35 % of the width.
        let want = |hue: Rgb, d: u32| {
            let a = 0.2 * (1.0 - d as f32 / (s.w as f32 * 0.35));
            let m = |h: u8, b: u8| (f32::from(h) * a + f32::from(b) * (1.0 - a)).round() as u8;
            [m(hue.0, roles.bar_bg.0), m(hue.1, roles.bar_bg.1), m(hue.2, roles.bar_bg.2), 255]
        };
        for (got, want) in [(left, want(roles.hues.purple, r)), (right, want(roles.hues.blue, r))] {
            assert!((0..4).all(|i| got[i].abs_diff(want[i]) <= 1), "scale {scale}: {got:?}, wanted {want:?}");
        }
        assert!(dist(s.at(0, y), roles.hues.purple) < dist(left, roles.hues.purple), "scale {scale}: stronger at the very end");
    }
}

fn luma(p: [u8; 4]) -> u32 {
    u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])
}

/// Raised: `raised` at the top easing to `bar_bg` at the bottom, a white highlight on the top
/// row between the corners.
#[test]
fn raised_is_lighter_at_the_top() {
    let roles = Roles::default();
    assert!(luma(opaque(roles.raised)) > luma(opaque(roles.bar_bg)), "the test bites only if raised is the lighter role");
    let mut p = fonts();
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Raised, 0.8, &roles, scale);
        let (band, r) = band_and_radius(&s);
        let x = s.w / 2;
        assert_eq!(s.at(x, band - 1), opaque(roles.bar_bg), "scale {scale}: the bottom row is bar_bg");
        assert_eq!(s.at(r - 1, band / 2), s.at(x, band / 2), "scale {scale}: a row is one colour");
        let rows: Vec<u32> = (s.e..band).map(|y| luma(s.at(x, y))).collect();
        assert!(rows.windows(2).all(|w| w[0] >= w[1]) && rows[0] > rows[rows.len() - 1], "scale {scale}: easing down");
        let top = s.at(x, 0);
        assert!(luma(top) > luma(opaque(roles.raised)), "scale {scale}: the highlight lightens the top row: {top:?}");
        assert_eq!(top[3], 255);
        assert!(luma(s.at(x, s.e)) <= luma(opaque(roles.raised)), "scale {scale}: the highlight is one logical px");
        assert!(luma(s.at(0, 0)) == 0, "scale {scale}: the corner pixel stays clear");
    }
}

/// The shadow is 6 logical px, from alpha 0.5, falling to 0, and below the band only: the surface
/// is the bar + 6 and the exclusive zone the bar.
#[test]
fn raised_shadow_is_deeper_and_unreserved() {
    let roles = Roles::default();
    let mut p = fonts();
    let placement = Placement::for_style(BarStyle::Raised, DEFAULT_HEIGHT);
    assert_eq!((placement.surface_height, placement.exclusive_zone), (DEFAULT_HEIGHT + 6, DEFAULT_HEIGHT as i32));
    for scale in [1, 2] {
        let s = bar(&mut p, BarStyle::Raised, 0.8, &roles, scale);
        let (band, _) = band_and_radius(&s);
        assert_eq!(band_rows(BarStyle::Raised, s.h, scale).1, band, "scale {scale}: the painter's band is the bar");
        let alphas: Vec<u8> = (band..s.h).map(|y| s.at(s.w / 2, y)[3]).collect();
        assert_eq!(alphas.len() as u32, 6 * s.e, "scale {scale}");
        assert_eq!(alphas[0], 128, "scale {scale}: round(0.5 × 255) right below the bar");
        assert_eq!(alphas.last(), Some(&0));
        assert!(alphas.windows(2).all(|w| w[0] > w[1]), "scale {scale}: falling, {alphas:?}");
    }
}

/// No glyph pixel is ever erased by a band surface: a full block inks every pixel it inks under
/// flat, on top of the outline, the stripe and the highlight.
#[test]
fn no_glyph_pixel_is_erased_by_the_band_surfaces() {
    use crate::layout::grid::style::Style;
    let roles = Roles { fg: Rgb(0xff, 0x00, 0xff), ..Roles::default() }; // unlike every role the surfaces use
    let groups = two_blocks(None);
    let mut grid = Grid::empty(COLUMNS);
    grid.write(0, 1, "█", Style::NORMAL); // over the left outline and the corner
    grid.write(5, 6, "█", Style::NORMAL); // over the top and bottom lines, mid-bar
    let empty = Grid::empty(COLUMNS);
    let mut p = fonts();
    for scale in [1, 2] {
        let flat = background(BarStyle::Flat, 0.8, ModuleColors::Icons, &groups);
        let (ink, none) = (
            Painted::new(&mut p, &grid, &roles, &flat, scale, DEFAULT_HEIGHT),
            Painted::new(&mut p, &empty, &roles, &flat, scale, DEFAULT_HEIGHT),
        );
        for style in [BarStyle::Ghost, BarStyle::Gradient, BarStyle::Stripe, BarStyle::Fade, BarStyle::Raised] {
            let bg = background(style, 0.8, ModuleColors::Icons, &groups);
            let rows = Placement::for_style(style, DEFAULT_HEIGHT).surface_height;
            let (with, without) =
                (Painted::new(&mut p, &grid, &roles, &bg, scale, rows), Painted::new(&mut p, &empty, &roles, &bg, scale, rows));
            let mut inked = 0;
            for y in 0..ink.h {
                for x in (ink.edge(0)..ink.edge(1)).chain(ink.edge(5)..ink.edge(6)) {
                    if ink.at(x, y) != none.at(x, y) {
                        inked += 1;
                        assert_ne!(with.at(x, y), without.at(x, y), "{style:?} scale {scale}: the glyph's pixel ({x}, {y}) erased");
                    }
                }
            }
            assert!(inked > 0, "{style:?} scale {scale}: the full blocks were drawn");
        }
    }
}

/// `scrim` fades vertically from `scrim_alpha(opacity)` at row 0 to 0 at the bottom, with no
/// border and no shadow; `veil` is a uniform translucent fill across the whole bar.
#[test]
fn scrim_and_veil_paint_borderless_translucent_full_width_bars() {
    use crate::layout::grid::gauge::Gauge;
    use crate::layout::grid::style::Style;
    let roles = Roles::default();
    let mut p = fonts();
    for scale in [1, 2] {
        let scrim = bar(&mut p, BarStyle::Scrim, 0.8, &roles, scale);
        assert_eq!(scrim.h, DEFAULT_HEIGHT * scrim.e, "no shadow rows");
        let top_a = scrim.at(scrim.w / 2, 0)[3];
        let mid_a = scrim.at(scrim.w / 2, scrim.h / 2)[3];
        let bot_a = scrim.at(scrim.w / 2, scrim.h - 1)[3];
        assert!(top_a > mid_a && mid_a > bot_a && bot_a == 0, "scale {scale}: top={top_a} mid={mid_a} bot={bot_a}");
        assert_eq!(scrim.at(0, 0), scrim.at(scrim.w / 2, 0), "full width, no left border or corner mask");

        let veil = bar(&mut p, BarStyle::Veil, 0.8, &roles, scale);
        assert_eq!(veil.h, DEFAULT_HEIGHT * veil.e);
        assert_eq!(veil.at(0, 0), premultiplied_rgba(roles.bar_bg, 102), "veil top-left");
        assert_eq!(veil.at(veil.w / 2, veil.h - 1), premultiplied_rgba(roles.bar_bg, 102), "veil bottom, no outline");

        // `Decoration::Clean` paints a 2px accent underline under `Style::ACTIVE` instead of a full-height fill.
        let mut grid = Grid::empty(COLUMNS);
        grid.write(1, 4, " 1 ", Style::ACTIVE);
        grid.gauge(Gauge { start: 10, end: 12, percent: 50, style: Style::ERROR });
        let bg = background(BarStyle::Scrim, 0.8, ModuleColors::None, &[]);
        let painted = Painted::new(&mut p, &grid, &roles, &bg, scale, DEFAULT_HEIGHT);
        let ws_x = u32::midpoint(painted.edge(1), painted.edge(4));
        assert_eq!(painted.at(ws_x, painted.h - 1), opaque(roles.accent), "active workspace underline at bottom");
        assert_ne!(painted.at(ws_x, 0), opaque(roles.accent_container), "no full-height accent_container block");
        let g_x = painted.edge(10) + 1;
        assert_ne!(painted.at(g_x, painted.h / 2), scrim.at(g_x, painted.h / 2), "inline gauge painted at vertical centre");
    }
}
