//! What the lock shows, painted into an ARGB8888 buffer: the clock, the date and the field.
//!
//! The clock and date are on bar_bg
//! (every output), the field and Caps Lock under them (the active one), all in one small content box
//! whose size depends on the fonts and the scale only, never on the output's.

use crate::password::field::FIELD_CELLS;
use crate::password::show::Show;
use crate::password::tone::Tone;
use crate::screen::layout::{self, CAPS_TEXT, DATE_CELLS, centred};
use crate::screen::stack::{self, Stack};
use crate::screen::view::View;
use alpheus_common::config::font::FontConfig;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::border::frame_ink::FrameInk;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::cells::box_size;
use alpheus_surface::boxed::content::padded;
use alpheus_surface::grid::style::Style;
use alpheus_surface::grid::text_width;
use alpheus_surface::grid::truncate::truncate;
use alpheus_surface::paint::grid_paint::GridPaint;

/// The lock's grid: no click lands on it, so its zones target nothing.
type Grid = alpheus_surface::grid::cells::Grid<()>;

pub struct Painter {
    roles: Roles,
    /// (clock, text); None when no font could be loaded: the lock shows its colour only.
    fonts: Option<(Fonts, Fonts)>,
    /// Logical row heights (`layout::sizes`).
    clock_row: u32,
    text_row: u32,
}

impl Painter {
    /// The theme's roles and two font sizes from bar.toml's `[font]`; a font that cannot load is a
    /// line, and a solid-colour lock.
    pub fn new(roles: Roles, font: &FontConfig) -> (Painter, Vec<String>) {
        let s = layout::sizes(font);
        let mut warnings = Vec::new();
        let mut load = |f: &FontConfig, row: u32| match Fonts::load(f, row) {
            Ok((fonts, w)) => {
                warnings.extend(w);
                Some(fonts)
            }
            Err(e) => {
                warnings.push(format!("fonts: {e}; the lock shows its colour only"));
                None
            }
        };
        let clock = load(&s.clock, s.clock_row);
        let text = load(&s.text, s.text_row);
        // Both loads read the same fonts: one line per distinct warning.
        let mut seen = std::collections::HashSet::new();
        warnings.retain(|w| seen.insert(w.clone()));
        (Painter { roles, fonts: clock.zip(text), clock_row: s.clock_row, text_row: s.text_row }, warnings)
    }

    pub fn solid(roles: Roles) -> Painter {
        Painter { roles, fonts: None, clock_row: 0, text_row: 0 }
    }

    pub fn bar_bg(&self) -> Rgb {
        self.roles.bar_bg
    }

    /// The content box's physical size at `scale`, the same on every output; None without fonts.
    pub fn content_size(&mut self, scale: i32) -> Option<(u32, u32)> {
        let e = scale.max(1) as u32;
        let (clock_row, text_row) = (self.clock_row, self.text_row);
        let (_, text) = self.fonts.as_mut()?;
        let (field_w, field_h) = field_size(text, text_row.saturating_mul(e), scale);
        Some(layout::content_size(clock_row, text_row, text.advance(scale), field_w, field_h, scale))
    }

    /// The column in the content box, physical px from its top; None without fonts.
    pub fn stack(&mut self, scale: i32) -> Option<Stack> {
        let e = scale.max(1) as u32;
        let (clock_row, text_row) = (self.clock_row.saturating_mul(e), self.text_row.saturating_mul(e));
        let (_, text) = self.fonts.as_mut()?;
        let (_, field_h) = field_size(text, text_row, scale);
        Some(stack::stack_in(layout::MARGIN_Y * e, clock_row, text_row, field_h, scale))
    }

    /// The whole content box (`w` × `h`, from `content_size`): bar_bg, the clock, the date, then the
    /// field band.
    pub fn content(&mut self, px: &mut [u8], w: u32, h: u32, scale: i32, view: &View) {
        fill_rows(px, w, 0, h, self.roles.bar_bg);
        let Some(st) = self.stack(scale) else { return };
        let e = scale.max(1) as u32;
        let Painter { roles, fonts, clock_row, text_row } = self;
        let Some((clock, text)) = fonts.as_mut() else { return };
        line(clock, roles, px, (w, h), st.clock_y, clock_row.saturating_mul(e), scale, view.time, Style::NORMAL);
        line(text, roles, px, (w, h), st.date_y, text_row.saturating_mul(e), scale, &truncate(view.date, DATE_CELLS), Style::MUTED);
        draw_band(text, roles, px, (w, h), &st, text_row.saturating_mul(e), scale, view);
    }
}

/// `text` in one row of `fonts`, centred across the surface at `y` (physical px): painted into a
/// scratch row (`Fonts::paint`, on bar_bg) then copied.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
fn line(fonts: &mut Fonts, roles: &Roles, px: &mut [u8], (w, h): (u32, u32), y: u32, row: u32, scale: i32, text: &str, style: Style) {
    let cells = text_width(text);
    if cells == 0 || row == 0 {
        return;
    }
    let mut grid = Grid::empty(cells);
    grid.write(0, cells, text, style);
    let width = ((f32::from(cells) * fonts.advance(scale)).ceil() as u32).clamp(1, w.max(1));
    let mut scratch = vec![0u8; width as usize * row as usize * 4];
    fonts.paint(&grid, roles, &mut scratch, width, row, scale);
    blit(px, w, h, &scratch, width, row, centred(w, width), y);
}

/// The field box's physical size: `FIELD_CELLS` plus the two pad cells, one row, the frame.
fn field_size(text: &mut Fonts, text_row: u32, scale: i32) -> (u32, u32) {
    let frame = text.frame(scale);
    let (w, h) = box_size(FIELD_CELLS + 2, 1, text.advance(scale), text_row, scale, &frame);
    let e = scale.max(1) as u32;
    (w.saturating_mul(e), h.saturating_mul(e))
}

/// The field (a pixel-framed box: dots, or a message) and Caps Lock under it, on the active output.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
fn draw_band(text: &mut Fonts, roles: &Roles, px: &mut [u8], size: (u32, u32), st: &Stack, text_row: u32, scale: i32, view: &View) {
    let Some(show) = view.field else { return };
    let mut content = Grid::empty(FIELD_CELLS);
    match show {
        Show::Dots(n) => {
            content.write(0, FIELD_CELLS, &"•".repeat(usize::from(n.min(FIELD_CELLS))), Style::NORMAL);
        }
        Show::Message(m, tone) => {
            let style = match tone {
                Tone::Dim => Style::MUTED,
                Tone::Error => Style::ERROR,
            };
            let t = truncate(m, FIELD_CELLS);
            let at = FIELD_CELLS.saturating_sub(text_width(&t)) / 2;
            content.write(at, FIELD_CELLS, &t, style);
        }
        Show::Empty => {}
    }
    let boxed = padded(&[content]);
    let (bw, bh) = field_size(text, text_row, scale);
    let mut scratch = vec![0u8; bw as usize * bh as usize * 4];
    text.paint_boxed(&boxed, roles, &mut scratch, bw, bh, text_row, scale, FrameInk::Border);
    blit_over(px, size.0, size.1, &scratch, bw, bh, centred(size.0, bw), st.field_y);
    // The refusal's own message takes the indicator row while it shows, cut to the box's width.
    // Otherwise Caps Lock (WARN) and, on multi-layout keymaps, the short layout name (MUTED)
    // share that row so the user sees both before typing.
    if let Some(detail) = view.detail {
        line(text, roles, px, size, st.caps_y, text_row, scale, &truncate(detail, FIELD_CELLS + 2), Style::ERROR);
    } else if view.caps
        && let Some(kb) = view.layout
    {
        let sep = " · ";
        let kb_cut = truncate(kb, FIELD_CELLS.saturating_sub(text_width(CAPS_TEXT) + text_width(sep)));
        let total = text_width(CAPS_TEXT) + text_width(sep) + text_width(&kb_cut);
        let mut grid = Grid::empty(total);
        let at_sep = text_width(CAPS_TEXT);
        let at_kb = at_sep + text_width(sep);
        grid.write(0, at_sep, CAPS_TEXT, Style::WARN);
        grid.write(at_sep, at_kb, sep, Style::MUTED);
        grid.write(at_kb, total, &kb_cut, Style::MUTED);
        let width = ((f32::from(total) * text.advance(scale)).ceil() as u32).clamp(1, size.0.max(1));
        let mut scratch = vec![0u8; width as usize * text_row as usize * 4];
        text.paint(&grid, roles, &mut scratch, width, text_row, scale);
        blit(px, size.0, size.1, &scratch, width, text_row, centred(size.0, width), st.caps_y);
    } else if view.caps {
        line(text, roles, px, size, st.caps_y, text_row, scale, CAPS_TEXT, Style::WARN);
    } else if let Some(kb) = view.layout {
        line(text, roles, px, size, st.caps_y, text_row, scale, &truncate(kb, FIELD_CELLS), Style::MUTED);
    }
}

/// Copies `src` (`sw` × `sh`) into `dst` at (x, y), clipped.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub fn blit(dst: &mut [u8], dw: u32, dh: u32, src: &[u8], sw: u32, sh: u32, x: u32, y: u32) {
    let cols = sw.min(dw.saturating_sub(x)) as usize * 4;
    for row in 0..sh.min(dh.saturating_sub(y)) as usize {
        let s0 = row * sw as usize * 4;
        let d0 = ((y as usize + row) * dw as usize + x as usize) * 4;
        if let (Some(s), Some(d)) = (src.get(s0..s0 + cols), dst.get_mut(d0..d0 + cols)) {
            d.copy_from_slice(s);
        }
    }
}

/// Like `blit`, premultiplied "over" an opaque surface: the box's transparent corners keep what is
/// under them.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub fn blit_over(dst: &mut [u8], dw: u32, dh: u32, src: &[u8], sw: u32, sh: u32, x: u32, y: u32) {
    let cols = sw.min(dw.saturating_sub(x)) as usize * 4;
    let over = |s: u8, d: u8, a: u8| (u32::from(s) + u32::from(d) * (255 - u32::from(a)) / 255).min(255) as u8;
    for row in 0..sh.min(dh.saturating_sub(y)) as usize {
        let s0 = row * sw as usize * 4;
        let d0 = ((y as usize + row) * dw as usize + x as usize) * 4;
        let (Some(s), Some(d)) = (src.get(s0..s0 + cols), dst.get_mut(d0..d0 + cols)) else { continue };
        for (&[sb, sg, sr, sa], [db, dg, dr, da]) in s.as_chunks::<4>().0.iter().zip(d.as_chunks_mut::<4>().0.iter_mut()) {
            (*db, *dg, *dr, *da) = (over(sb, *db, sa), over(sg, *dg, sa), over(sr, *dr, sa), 0xff);
        }
    }
}

/// Opaque `rgb` over rows [y0, y1) of a `w`-wide buffer, clipped.
pub fn fill_rows(px: &mut [u8], w: u32, y0: u32, y1: u32, Rgb(r, g, b): Rgb) {
    let start = y0 as usize * w as usize * 4;
    let end = (y1 as usize * w as usize * 4).min(px.len());
    if let Some(rows) = px.get_mut(start..end) {
        for p in rows.as_chunks_mut::<4>().0 {
            *p = [b, g, r, 0xff];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::password::{field::WRONG, tone::Tone};

    fn painter() -> Painter {
        let (p, warnings) = Painter::new(Roles::default(), &FontConfig::default());
        assert!(p.fonts.is_some(), "{warnings:?}");
        p
    }

    fn view(field: Option<Show>, caps: bool) -> View<'static> {
        View { time: "12:34", date: "Friday 9 October", field, caps, layout: None, detail: None }
    }

    fn count(px: &[u8], Rgb(r, g, b): Rgb) -> usize {
        px.as_chunks::<4>().0.iter().filter(|p| p[0] == b && p[1] == g && p[2] == r).count()
    }

    fn rows(px: &[u8], w: u32, y0: u32, y1: u32) -> &[u8] {
        let h = (px.len() / 4 / w as usize) as u32;
        &px[(y0 * w * 4) as usize..(y1.min(h) * w * 4) as usize]
    }

    /// A content box painted at `scale`: pixels, its size and the stack.
    fn painted_at(view: &View, scale: i32) -> (Vec<u8>, (u32, u32), Stack) {
        let mut p = painter();
        let (w, h) = p.content_size(scale).unwrap();
        let mut px = vec![0u8; (w * h * 4) as usize];
        p.content(&mut px, w, h, scale, view);
        (px, (w, h), p.stack(scale).unwrap())
    }

    fn painted(field: Option<Show>, caps: bool) -> (Vec<u8>, (u32, u32), Stack) {
        painted_at(&view(field, caps), 1)
    }

    #[test]
    fn two_content_buffers_fit_1_mb_at_scale_1() {
        let (w, h) = painter().content_size(1).unwrap();
        assert!(u64::from(w) * u64::from(h) * 4 <= 512 * 1024, "{w}x{h}: two buffers must fit 1 MB");
    }

    #[test]
    fn scale_two_doubles_the_content_box() {
        let mut p = painter();
        let (w1, h1) = p.content_size(1).unwrap();
        let (w2, h2) = p.content_size(2).unwrap();
        assert!(w2.abs_diff(2 * w1) <= 2 && h2.abs_diff(2 * h1) <= 2, "{w1}x{h1} at 1, {w2}x{h2} at 2");
    }

    /// The widest of everything on one box: no ink on the outer row or column, at both scales.
    #[test]
    fn no_text_is_clipped_at_scale_1_and_2() {
        use crate::password::field::ACCOUNT_REFUSED;
        let r = Roles::default();
        let detail = "Your account has expired; please contact your system administrator and ask for a new one.";
        for scale in [1, 2] {
            let show = Show::Message(ACCOUNT_REFUSED, Tone::Error);
            let v = View {
                time: "23:59",
                date: "Wednesday 30 September",
                field: Some(show),
                caps: true,
                layout: Some("fr"),
                detail: Some(detail),
            };
            for v in [v, View { field: Some(Show::Dots(FIELD_CELLS)), detail: None, ..v }] {
                let (px, (w, h), _) = painted_at(&v, scale);
                let ink = |x: u32, y: u32| {
                    let o = ((y * w + x) * 4) as usize;
                    px[o..o + 4] != [r.bar_bg.2, r.bar_bg.1, r.bar_bg.0, 0xff]
                };
                assert!((0..w).all(|x| !ink(x, 0) && !ink(x, h - 1)), "ink on a row edge at scale {scale}");
                assert!((0..h).all(|y| !ink(0, y) && !ink(w - 1, y)), "ink on a column edge at scale {scale}");
                // The top and bottom margins hold at least 8 logical px of bar_bg.
                let rows: Vec<u32> = (0..h).filter(|&y| (0..w).any(|x| ink(x, y))).collect();
                let margin = 8 * scale as u32; // the designed margin, not the constant under test
                assert!(rows.first().is_some_and(|&y| y >= margin), "top margin under {margin} px at scale {scale}");
                assert!(rows.last().is_some_and(|&y| h - 1 - y >= margin), "bottom margin under {margin} px at scale {scale}");
            }
        }
    }

    #[test]
    fn the_clock_and_date_are_centred_on_bar_bg() {
        let r = Roles::default();
        let (px, (w, _), st) = painted(None, false);
        assert_eq!(count(rows(&px, w, 0, st.clock_y), r.bar_bg) as u32, st.clock_y * w, "nothing above the clock");
        let clock = rows(&px, w, st.clock_y, st.date_y);
        assert!(count(clock, r.fg) > 100, "the clock's digits in fg");
        assert!(count(rows(&px, w, st.date_y, st.field_y), r.fg_dim) > 20, "the date in fg_dim");
        assert_eq!(count(&px, r.popup_bg), 0, "no field on an inactive output");
        let xs: Vec<u32> = clock
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, p)| p[2] == r.fg.0 && p[1] == r.fg.1 && p[0] == r.fg.2)
            .map(|(i, _)| i as u32 % w)
            .collect();
        let (left, right) = (xs.iter().min().unwrap(), w - 1 - xs.iter().max().unwrap());
        assert!(left.abs_diff(right) <= 40, "centred: {left} px left, {right} px right");
    }

    #[test]
    fn the_field_shows_only_on_the_active_output() {
        let r = Roles::default();
        let (px, (w, _), st) = painted(Some(Show::Empty), false);
        let field = count(rows(&px, w, st.field_y, st.caps_y), r.popup_bg);
        assert!(field > 500, "the field's box: {field}");
        assert_eq!(count(&px, r.popup_bg), field, "and nowhere else");
    }

    #[test]
    fn more_dots_more_ink() {
        let r = Roles::default();
        let (three, (w, _), st) = painted(Some(Show::Dots(3)), false);
        let (nine, _, _) = painted(Some(Show::Dots(9)), false);
        assert!(count(rows(&nine, w, st.field_y, st.caps_y), r.fg) > count(rows(&three, w, st.field_y, st.caps_y), r.fg));
    }

    #[test]
    fn a_wrong_password_reads_in_error() {
        let r = Roles::default();
        let (px, (w, _), st) = painted(Some(Show::Message(WRONG, Tone::Error)), false);
        assert!(count(rows(&px, w, st.field_y, st.caps_y), r.error) > 20);
    }

    /// The refusal's own message reads under the field in `error`, cut to the box's width, in the
    /// row Caps Lock uses (the detail wins that row while it shows).
    #[test]
    fn an_account_refusal_shows_its_message_under_the_field() {
        let r = Roles::default();
        let mut p = painter();
        let (w, h) = p.content_size(1).unwrap();
        let long = "Your account has expired; please contact your system administrator and ask for a new one.";
        let paint = |p: &mut Painter, detail: Option<&str>, caps: bool| {
            let mut px = vec![0u8; (w * h * 4) as usize];
            let show = Show::Message(crate::password::field::ACCOUNT_REFUSED, Tone::Error);
            p.content(&mut px, w, h, 1, &View { detail, caps, ..view(Some(show), false) });
            px
        };
        let st = p.stack(1).unwrap();
        let (plain, with) = (paint(&mut p, None, false), paint(&mut p, Some(long), false));
        assert_eq!(count(rows(&plain, w, st.caps_y, st.bottom), r.error), 0, "no message, nothing under the field");
        assert!(count(rows(&with, w, st.caps_y, st.bottom), r.error) > 100, "the message under the field, in error");
        // Never wider than the field's box.
        let (bw, _) = field_size(&mut p.fonts.as_mut().unwrap().1, p.text_row, 1);
        let (left, right) = (centred(w, bw), centred(w, bw) + bw);
        let band = rows(&with, w, st.caps_y, st.bottom);
        let xs: Vec<u32> = band
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, px)| px[2] == r.error.0 && px[1] == r.error.1 && px[0] == r.error.2)
            .map(|(i, _)| i as u32 % w)
            .collect();
        assert!(
            xs.iter().all(|x| (left..right).contains(x)),
            "cut to the box: {:?}..{:?} in {left}..{right}",
            xs.iter().min(),
            xs.iter().max()
        );
        // The detail takes Caps Lock's row; without a detail Caps Lock is back.
        let both = paint(&mut p, Some(long), true);
        assert_eq!(count(rows(&both, w, st.caps_y, st.bottom), r.warn), 0, "the detail wins the row");
        assert!(count(rows(&paint(&mut p, None, true), w, st.caps_y, st.bottom), r.warn) > 20);
    }

    /// Every message the field can show fits its width whole: a cut "Account refused by the …"
    /// would hide Mae's wording (the headless screenshot caught it at 24 cells).
    #[test]
    fn every_field_message_fits_the_field() {
        use crate::password::field::{ACCOUNT_REFUSED, CHECKING, TOO_LONG, UNAVAILABLE};
        for m in [CHECKING, WRONG, TOO_LONG, ACCOUNT_REFUSED, UNAVAILABLE] {
            assert!(text_width(m) <= FIELD_CELLS, "{m:?} is {} cells, the field {FIELD_CELLS}", text_width(m));
        }
    }

    #[test]
    fn caps_lock_shows_in_warn_on_the_active_output_only() {
        let r = Roles::default();
        let (on, (w, _), st) = painted(Some(Show::Empty), true);
        assert!(count(rows(&on, w, st.caps_y, st.bottom), r.warn) > 20);
        let (off, _, _) = painted(None, true);
        assert_eq!(count(&off, r.warn), 0, "no field, no indicator");
    }

    #[test]
    fn layout_shows_in_muted_and_shares_row_with_caps_lock() {
        let r = Roles::default();
        let plain = View { layout: None, ..view(Some(Show::Empty), false) };
        let with_kb = View { layout: Some("fr"), ..plain };
        let with_both = View { caps: true, ..with_kb };

        let (px_plain, (w, _), st) = painted_at(&plain, 1);
        let (px_kb, _, _) = painted_at(&with_kb, 1);
        let (px_both, _, _) = painted_at(&with_both, 1);

        assert_eq!(count(rows(&px_plain, w, st.caps_y, st.bottom), r.fg_dim), 0);
        assert!(count(rows(&px_kb, w, st.caps_y, st.bottom), r.fg_dim) > 10, "layout alone paints in muted");
        assert!(count(rows(&px_both, w, st.caps_y, st.bottom), r.warn) > 20, "Caps Lock stays warn when sharing the row");
        assert!(count(rows(&px_both, w, st.caps_y, st.bottom), r.fg_dim) > 10, "layout stays muted next to Caps Lock");

        let inactive = View { field: None, ..with_both };
        let (px_inactive, _, _) = painted_at(&inactive, 1);
        assert_eq!(count(rows(&px_inactive, w, st.caps_y, st.bottom), r.fg_dim), 0, "no field, no layout indicator");
    }

    #[test]
    fn without_fonts_it_paints_its_colour_only() {
        let r = Roles::default();
        let mut p = Painter::solid(r);
        assert_eq!(p.content_size(1), None);
        let (w, h) = (80, 60);
        let mut px = vec![0u8; (w * h * 4) as usize];
        p.content(&mut px, w, h, 1, &view(Some(Show::Dots(3)), true));
        assert_eq!(count(&px, r.bar_bg) as u32, w * h);
    }

    #[test]
    fn blits_clip_and_blend() {
        let mut dst = vec![0u8; 4 * 4 * 4];
        let src = vec![9u8; 8 * 8 * 4];
        blit(&mut dst, 4, 4, &src, 8, 8, 2, 2);
        assert_eq!(&dst[(2 * 4 + 2) * 4..(2 * 4 + 3) * 4], &[9, 9, 9, 9]);
        assert_eq!(&dst[0..4], &[0, 0, 0, 0]);
        let mut under = vec![100u8; 4];
        blit_over(&mut under, 1, 1, &[0, 0, 0, 0], 1, 1, 0, 0);
        assert_eq!(&under[..3], &[100, 100, 100], "transparent keeps what is under");
        blit_over(&mut under, 1, 1, &[7, 8, 9, 255], 1, 1, 0, 0);
        assert_eq!(&under[..], &[7, 8, 9, 255]);
        blit_over(&mut under, 1, 1, &[1, 1, 1, 1], 5, 5, 3, 3); // a source shorter than claimed: no panic
    }
}
