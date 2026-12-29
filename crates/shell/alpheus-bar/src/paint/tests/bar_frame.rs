//! The property `BarFrame` owes: a frame repainted in columns is the frame painted whole, pixel
//! for pixel, under every style. Each case paints A, then B over it, into a buffer of garbage, and
//! compares with B painted whole by `paint_bar`.

use super::super::*;
use crate::layout::grid::group_kind::GroupKind;
use crate::layout::grid::hue::Hue;
use crate::layout::grid::style::Style;
use crate::layout::placement::Placement;
use crate::paint::background::Background;
use crate::paint::bar_frame::BarFrame;
use crate::paint::tests::bar_shapes::fonts;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_config::bar::bar_config::DEFAULT_HEIGHT;

const COLUMNS: u16 = 60;
const VOLUME: char = '\u{f028}';
const BELL: char = '\u{f0f3}';

/// What a case shows: a title on the left, a clock in the middle, the status on the right.
#[derive(Clone, Copy)]
struct Shown {
    title: &'static str,
    title_style: Style,
    clock: &'static str,
    status: &'static str,
}

const A: Shown = Shown { title: "editor", title_style: Style::ACTIVE, clock: "12:34", status: "45%" };

fn grid(s: Shown) -> Grid {
    let mut g = Grid::empty(COLUMNS);
    g.write(2, 20, s.title, s.title_style);
    g.write(28, 33, s.clock, Style::NORMAL);
    g.write(44, 46, &format!("{VOLUME} "), Style::NORMAL);
    g.write(46, 52, s.status, Style::NORMAL);
    g.write(53, 54, &BELL.to_string(), Style::NORMAL);
    for (kind, start, end, hue) in
        [(GroupKind::Workspaces, 1, 21, None), (GroupKind::Clock, 27, 34, Some(Hue::Purple)), (GroupKind::Status, 43, 55, Some(Hue::Blue))]
    {
        g.group(Group { kind, start, end, hue });
    }
    g.set_split(36);
    g.set_centred();
    g
}

/// What one bar is painted with, besides its grid.
#[derive(Clone, Copy)]
struct Look {
    style: BarStyle,
    module_colors: ModuleColors,
    scale: i32,
    roles: Roles,
    opacity: f32,
    hovered: Option<u16>,
    columns_px: u32,
}

impl Look {
    fn new(style: BarStyle, module_colors: ModuleColors, scale: i32) -> Look {
        Look { style, module_colors, scale, roles: Roles::default(), opacity: 0.8, hovered: None, columns_px: 0 }
    }

    fn size(&self, fonts: &mut Fonts) -> (u32, u32) {
        let band = (f32::from(COLUMNS) * fonts.advance(self.scale)).ceil() as u32;
        let w = band + 2 * band_inset(self.style) * self.scale as u32 + self.columns_px;
        (w, Placement::for_style(self.style, DEFAULT_HEIGHT).surface_height * self.scale as u32)
    }

    fn background<'a>(&self, grid: &'a Grid) -> Background<'a> {
        Background {
            style: self.style,
            opacity: self.opacity,
            module_colors: self.module_colors,
            groups: grid.groups(),
            hovered: self.hovered,
        }
    }

    fn whole(&self, fonts: &mut Fonts, grid: &Grid) -> Vec<u8> {
        let (w, h) = self.size(fonts);
        let mut px = vec![0x11; (w * h * 4) as usize];
        fonts.paint_bar(grid, &self.roles, &self.background(grid), &mut px, (w, h, self.scale));
        px
    }

    /// `grid` painted through `frame` into a buffer of `garbage`: the pixels, and whether only
    /// columns were painted.
    fn over(&self, frame: &mut BarFrame, fonts: &mut Fonts, grid: &Grid, garbage: u8) -> (Vec<u8>, bool) {
        let (w, h) = self.size(fonts);
        let mut px = vec![garbage; (w * h * 4) as usize];
        let partial = frame.paint(fonts, grid, &self.roles, &self.background(grid), &mut px, (w, h, self.scale));
        (px, partial)
    }
}

/// The first pixel where `got` and `want` differ, `None` when they are the same.
fn differs(got: &[u8], want: &[u8], width: u32) -> Option<(u32, u32)> {
    let at = got.iter().zip(want).position(|(a, b)| a != b)? as u32 / 4;
    Some((at % width, at / width))
}

fn check(look: Look, fonts: &mut Fonts, frame: &mut BarFrame, shown: Shown, partial: Option<bool>) {
    let grid = grid(shown);
    let (got, was_partial) = look.over(frame, fonts, &grid, 0x5a);
    let want = look.whole(fonts, &grid);
    let case = format!("{:?} {:?} scale {} {:?} {}", look.style, look.module_colors, look.scale, shown.title, shown.status);
    assert_eq!(differs(&got, &want, look.size(fonts).0), None, "{case}");
    if let Some(partial) = partial {
        assert_eq!(was_partial, partial, "{case}: partial");
    }
}

#[test]
fn a_repaint_in_columns_is_the_whole_repaint_under_every_style() {
    let mut fonts = fonts();
    let steps = [
        Shown { status: "50%", ..A },                               // same width
        Shown { status: "100%", ..A },                              // longer
        Shown { status: "9%", ..A },                                // shorter
        Shown { status: "", ..A },                                  // gone
        Shown { title: "a much longer title", ..A },                // the left side
        Shown { title_style: Style::NORMAL, ..A },                  // only a style
        Shown { title: "\u{4e2d}\u{6587} x", clock: "12:35", ..A }, // wide characters, two places
        A,                                                          // back
        A,                                                          // unchanged
    ];
    for style in BarStyle::ALL {
        for module_colors in [ModuleColors::Icons, ModuleColors::Pills] {
            for scale in [1, 2] {
                let look = Look::new(style, module_colors, scale);
                let mut frame = BarFrame::default();
                check(look, &mut fonts, &mut frame, A, Some(false));
                for shown in steps {
                    check(look, &mut fonts, &mut frame, shown, Some(true));
                }
            }
        }
    }
}

#[test]
fn anything_but_the_cells_changing_repaints_whole() {
    let mut fonts = fonts();
    for style in [BarStyle::Flat, BarStyle::Floating, BarStyle::Halo, BarStyle::Islands, BarStyle::Ghost] {
        let look = Look::new(style, ModuleColors::Pills, 1);
        let roles = Roles { bar_bg: Rgb(1, 2, 3), fg: Rgb(200, 100, 50), ..look.roles };
        let others = [
            Look { roles, ..look },
            Look { scale: 2, ..look },
            Look { columns_px: 40, ..look },
            Look { opacity: 0.4, ..look },
            Look { hovered: Some(43), ..look },
            Look { module_colors: ModuleColors::Icons, ..look },
            Look::new(BarStyle::Underline, ModuleColors::Pills, 1),
        ];
        for other in others {
            let mut frame = BarFrame::default();
            check(look, &mut fonts, &mut frame, A, Some(false));
            check(other, &mut fonts, &mut frame, A, Some(false));
        }
        let mut frame = BarFrame::default();
        check(look, &mut fonts, &mut frame, A, Some(false));
        frame.forget();
        check(look, &mut fonts, &mut frame, A, Some(false));
    }
}

/// Blocks that move or grow are drawn outside the cells that changed: the whole bar is repainted,
/// except under `flat`, which draws none.
#[test]
fn changed_blocks_repaint_whole_except_under_flat() {
    let mut fonts = fonts();
    for style in BarStyle::ALL {
        let look = Look::new(style, ModuleColors::Icons, 1);
        let (mut frame, a) = (BarFrame::default(), grid(A));
        look.over(&mut frame, &mut fonts, &a, 0);
        let mut b = grid(A);
        b.group(Group { kind: GroupKind::Status, start: 56, end: 59, hue: None });
        let (got, partial) = look.over(&mut frame, &mut fonts, &b, 0x5a);
        assert_eq!(differs(&got, &look.whole(&mut fonts, &b), look.size(&mut fonts).0), None, "{style:?}");
        assert_eq!(partial, style == BarStyle::Flat, "{style:?}");
    }
}

/// Glyphs of a fallback face that ink two cells past their own (U+021F, U+1E27, U+1E38 in the
/// test fonts): their columns are repainted when they come and go, and they are drawn again when
/// a neighbour changes.
#[test]
fn a_glyph_reaching_past_its_cell_is_repainted_with_it() {
    let mut fonts = fonts();
    for (far, scale) in ['\u{21f}', '\u{1e27}', '\u{1e38}'].into_iter().flat_map(|c| [(c, 1), (c, 2)]) {
        let look = Look::new(BarStyle::Flat, ModuleColors::Icons, scale);
        fonts.set_scale(scale);
        assert_eq!(fonts.overhang(far, false), 2, "{far:?}: the case the test needs");
        let with = |ch: char, after: char| {
            let mut g = Grid::empty(COLUMNS);
            g.write(10, 11, &ch.to_string(), Style::NORMAL);
            g.write(13, 14, &after.to_string(), Style::NORMAL);
            g
        };
        let mut frame = BarFrame::default();
        for g in [with(' ', 'a'), with(far, 'a'), with(far, 'b'), with(' ', 'b'), with(far, 'b')] {
            let (got, _) = look.over(&mut frame, &mut fonts, &g, 0x5a);
            assert_eq!(differs(&got, &look.whole(&mut fonts, &g), look.size(&mut fonts).0), None, "{far:?} {}", g.text());
        }
    }
}

/// Under `chips` the icon's square runs from the block's start to the icon: an icon moving far
/// repaints the unchanged cells between.
#[test]
fn a_chip_square_is_repainted_up_to_its_icon() {
    let mut fonts = fonts();
    for scale in [1, 2] {
        let look = Look::new(BarStyle::Chips, ModuleColors::Icons, scale);
        let with = |col: u16| {
            let mut g = Grid::empty(COLUMNS);
            g.write(col, col + 1, &VOLUME.to_string(), Style::NORMAL);
            g.group(Group { kind: GroupKind::Status, start: 10, end: 40, hue: Some(Hue::Blue) });
            g
        };
        let mut frame = BarFrame::default();
        for g in [with(12), with(30), with(12)] {
            let (got, _) = look.over(&mut frame, &mut fonts, &g, 0x5a);
            assert_eq!(differs(&got, &look.whole(&mut fonts, &g), look.size(&mut fonts).0), None, "scale {scale} {}", g.text());
        }
    }
}

/// Other fonts at the same advance: nothing of the frame they drew holds, `forget` or not.
#[test]
fn other_fonts_repaint_whole() {
    let (mut old, mut new) = (fonts(), fonts());
    let look = Look::new(BarStyle::Flat, ModuleColors::Icons, 1);
    assert_eq!(old.advance(1).to_bits(), new.advance(1).to_bits());
    let mut frame = BarFrame::default();
    check(look, &mut old, &mut frame, A, Some(false));
    check(look, &mut old, &mut frame, A, Some(true));
    check(look, &mut new, &mut frame, A, Some(false));
}
